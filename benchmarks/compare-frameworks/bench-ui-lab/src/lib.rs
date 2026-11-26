//! Heavy, fair benchmark workloads for `ui-lab` comparing BOTH:
//! - `SoftwareRenderer` (CPU `tiny-skia` + cached `TextEngine`)
//! - `GpuOffscreenRenderer` (GPU `wgpu 30` Instanced SDF Quads + Glyph Atlas)

pub mod phase1_1;

use taffy::prelude::*;
use uicraft_behaviors::{
    CheckedState, InputEvent, Key, Modifiers, NodeId, Orientation, Rect, Role, SelectionMode,
    SemanticsNode, SemanticsTree, Size, TimerId, Timestamp, audit_semantics_tree,
};
use uicraft_primitives::{Listbox, ListboxItem, ScrollArea};
use uicraft_runtime::a11y::to_tree_update;
use uicraft_runtime::{
    Color, DamageTracker, GpuOffscreenRenderer, PaintCx, Scene, SoftwareRenderer, TextEngine,
    TextStyle,
};

const VP_W: f64 = 1280.0;
const VP_H: f64 = 720.0;

/// 1. Event dispatch: 100 keyboard ArrowDown events on a 100-item `Listbox`.
pub struct UiLabListBench {
    listbox: Listbox,
}

impl UiLabListBench {
    pub fn new(count: usize) -> Self {
        let items = (0..count).map(|i| ListboxItem {
            id: NodeId(i as u64 + 1),
            label: format!("Mục #{i}"),
            disabled: false,
        });
        let mut listbox = Listbox::new(items, SelectionMode::Single, TimerId(1));
        listbox.handle_event(
            &InputEvent::KeyDown {
                key: Key::Home,
                repeat: false,
                modifiers: Modifiers::default(),
            },
            Timestamp(0),
        );
        Self { listbox }
    }

    pub fn step_events(&mut self, steps: usize) -> Option<NodeId> {
        let ev = InputEvent::KeyDown {
            key: Key::ArrowDown,
            repeat: false,
            modifiers: Modifiers::default(),
        };
        for i in 0..steps {
            let _ = self.listbox.handle_event(&ev, Timestamp(i as u64 * 16));
        }
        self.listbox.focused()
    }
}

/// Xây `Scene` bảng dữ liệu ảo hóa 100.000 dòng × 8 cột có chữ thật + clipping + tái sử dụng `TaffyTree`!
fn build_virtual_table_scene(
    taffy: &mut TaffyTree<()>,
    scene: &mut Scene,
    total_rows: usize,
    scroll_offset_y: f64,
) -> usize {
    let viewport = Size {
        width: VP_W,
        height: VP_H,
    };
    let row_h = 30.0;
    let content = Size {
        width: VP_W,
        height: total_rows as f64 * row_h,
    };
    let mut area = ScrollArea::new(NodeId(1), NodeId(2), viewport, content);
    let _ = area.handle_event(
        &InputEvent::PointerWheel {
            delta_x: 0.0,
            delta_y: -scroll_offset_y,
            target: Some(NodeId(1)),
        },
        viewport.height,
    );
    let range = area.visible_range(total_rows, row_h, viewport.height, 1);

    taffy.clear();
    let mut rows = Vec::with_capacity(range.len());
    for _ in range.clone() {
        let row = taffy
            .new_leaf(Style {
                size: taffy::Size {
                    width: Dimension::percent(1.0),
                    height: Dimension::length(row_h as f32),
                },
                ..Default::default()
            })
            .unwrap();
        rows.push(row);
    }
    let root = taffy
        .new_with_children(
            Style {
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                size: taffy::Size {
                    width: Dimension::length(VP_W as f32),
                    height: Dimension::length(VP_H as f32),
                },
                ..Default::default()
            },
            &rows,
        )
        .unwrap();
    taffy
        .compute_layout(
            root,
            taffy::Size {
                width: AvailableSpace::Definite(VP_W as f32),
                height: AvailableSpace::Definite(VP_H as f32),
            },
        )
        .unwrap();

    scene.clear_commands();
    let mut cx = PaintCx::new(viewport, scene);
    cx.clear(15, 23, 42);
    cx.push_clip(Rect {
        x: 0.0,
        y: 0.0,
        width: VP_W,
        height: VP_H,
    });

    let col_w = VP_W / 8.0;
    let text_style = TextStyle::new(13.0, (226, 232, 240));

    for (row_idx, &leaf) in range.clone().zip(&rows) {
        let lay = taffy.layout(leaf).unwrap();
        let row_rect = Rect {
            x: lay.location.x as f64,
            y: lay.location.y as f64,
            width: lay.size.width as f64,
            height: lay.size.height as f64,
        };
        let bg = if row_idx % 2 == 0 {
            Color::from_rgba8(30, 41, 59, 255)
        } else {
            Color::from_rgba8(24, 33, 47, 255)
        };
        cx.fill_rounded_rect(row_rect, 2.0, bg);
        for col in 0..8 {
            let cell = Rect {
                x: row_rect.x + col as f64 * col_w + 8.0,
                y: row_rect.y + 6.0,
                width: col_w - 16.0,
                height: row_h - 8.0,
            };
            cx.draw_text_left(cell, &format!("R{row_idx}·C{col}"), text_style);
        }
    }
    cx.pop_clip();
    range.len() * 8
}

/// Xây `Scene` Dashboard nặng gồm 500 widget (bo góc + viền + chữ tiếng Việt thật!),
/// tái sử dụng `TaffyTree` không cấp phát lại giữa các frame!
fn build_dashboard_500_scene_with_hover(
    taffy: &mut TaffyTree<()>,
    scene: &mut Scene,
    hovered_idx: Option<usize>,
) -> usize {
    let viewport = Size {
        width: VP_W,
        height: VP_H,
    };
    let count = 500usize;
    taffy.clear();
    let mut leaves = Vec::with_capacity(count);
    for _ in 0..count {
        let leaf = taffy
            .new_leaf(Style {
                size: taffy::Size {
                    width: Dimension::length(118.0),
                    height: Dimension::length(34.0),
                },
                margin: taffy::Rect::length(4.0),
                ..Default::default()
            })
            .unwrap();
        leaves.push(leaf);
    }
    let root = taffy
        .new_with_children(
            Style {
                display: Display::Flex,
                flex_wrap: FlexWrap::Wrap,
                size: taffy::Size {
                    width: Dimension::length(VP_W as f32),
                    height: Dimension::length(VP_H as f32),
                },
                padding: taffy::Rect::length(8.0),
                ..Default::default()
            },
            &leaves,
        )
        .unwrap();
    taffy
        .compute_layout(
            root,
            taffy::Size {
                width: AvailableSpace::Definite(VP_W as f32),
                height: AvailableSpace::Definite(VP_H as f32),
            },
        )
        .unwrap();

    scene.clear_commands();
    let mut cx = PaintCx::new(viewport, scene);
    cx.clear(15, 23, 42);
    cx.push_clip(Rect {
        x: 0.0,
        y: 0.0,
        width: VP_W,
        height: VP_H,
    });

    let style = TextStyle::new(12.5, (248, 250, 252)).bold(true);
    for (i, &leaf) in leaves.iter().enumerate() {
        let lay = taffy.layout(leaf).unwrap();
        let rect = Rect {
            x: lay.location.x as f64,
            y: lay.location.y as f64,
            width: lay.size.width as f64,
            height: lay.size.height as f64,
        };
        let fill = if hovered_idx == Some(i) {
            Color::from_rgba8(59, 130, 246, 255)
        } else if i % 2 == 0 {
            Color::from_rgba8(30, 58, 138, 255)
        } else {
            Color::from_rgba8(30, 41, 59, 255)
        };
        cx.fill_rounded_rect(rect, 8.0, fill);
        cx.stroke_rounded_rect(rect, 8.0, 1.5, Color::from_rgba8(71, 85, 105, 255));
        cx.draw_text_centered(rect, &format!("Nút #{i:03}"), style);
    }
    cx.pop_clip();
    count
}

fn build_dashboard_500_scene(taffy: &mut TaffyTree<()>, scene: &mut Scene) -> usize {
    build_dashboard_500_scene_with_hover(taffy, scene, None)
}

/// 5. Exact Pixel Damage Partial Update: chỉ đổi hover 1 nút giữa Dashboard 500 widgets (`1280×720`)!
pub struct UiLabPartialBench {
    scene_a: Scene,
    scene_b: Scene,
    toggle: bool,
    tracker: DamageTracker,
    text: TextEngine,
    sw: SoftwareRenderer,
}

impl Default for UiLabPartialBench {
    fn default() -> Self {
        Self::new()
    }
}

impl UiLabPartialBench {
    pub fn new() -> Self {
        let mut taffy = TaffyTree::with_capacity(512);
        let mut scene_a = Scene::new();
        let mut scene_b = Scene::new();
        build_dashboard_500_scene_with_hover(&mut taffy, &mut scene_a, Some(42));
        build_dashboard_500_scene_with_hover(&mut taffy, &mut scene_b, None);
        let mut tracker = DamageTracker::new();
        let mut text = TextEngine::new();
        let mut sw = SoftwareRenderer::new(VP_W as u32, VP_H as u32).expect("valid pixmap");
        let rep = tracker.diff_and_commit(&scene_a, VP_W as u32, VP_H as u32, 1.0);
        sw.render_scene_damaged(&scene_a, &rep, &mut text, 1.0);
        Self {
            scene_a,
            scene_b,
            toggle: false,
            tracker,
            text,
            sw,
        }
    }

    pub fn step_partial_cpu(&mut self) -> usize {
        self.toggle = !self.toggle;
        let scene = if self.toggle {
            &self.scene_b
        } else {
            &self.scene_a
        };
        let rep = self
            .tracker
            .diff_and_commit(scene, VP_W as u32, VP_H as u32, 1.0);
        self.sw
            .render_scene_damaged(scene, &rep, &mut self.text, 1.0)
    }
}

pub struct UiLabGpuPartialBench {
    scene_a: Scene,
    scene_b: Scene,
    toggle: bool,
    tracker: DamageTracker,
    text: TextEngine,
    gpu: GpuOffscreenRenderer,
}

impl UiLabGpuPartialBench {
    pub fn try_new() -> Result<Self, String> {
        let mut taffy = TaffyTree::with_capacity(512);
        let mut scene_a = Scene::new();
        let mut scene_b = Scene::new();
        build_dashboard_500_scene_with_hover(&mut taffy, &mut scene_a, Some(42));
        build_dashboard_500_scene_with_hover(&mut taffy, &mut scene_b, None);
        let mut tracker = DamageTracker::new();
        let mut text = TextEngine::new();
        let mut gpu = GpuOffscreenRenderer::try_new(VP_W as u32, VP_H as u32)?;
        let rep = tracker.diff_and_commit(&scene_a, VP_W as u32, VP_H as u32, 1.0);
        gpu.render_scene_damaged(&scene_a, &rep, &mut text, 1.0);
        Ok(Self {
            scene_a,
            scene_b,
            toggle: false,
            tracker,
            text,
            gpu,
        })
    }

    pub fn step_partial_gpu(&mut self) -> usize {
        self.toggle = !self.toggle;
        let scene = if self.toggle {
            &self.scene_b
        } else {
            &self.scene_a
        };
        let rep = self
            .tracker
            .diff_and_commit(scene, VP_W as u32, VP_H as u32, 1.0);
        self.gpu
            .render_scene_damaged(scene, &rep, &mut self.text, 1.0)
    }
}

/// 2 & 4 (Software CPU): chạy full pipeline Display List + Text Cache + tái sử dụng `TaffyTree` + SoftwareRenderer.
pub struct UiLabSoftwareBench {
    taffy: TaffyTree<()>,
    scene: Scene,
    text: TextEngine,
    sw: SoftwareRenderer,
}

impl Default for UiLabSoftwareBench {
    fn default() -> Self {
        Self::new()
    }
}

impl UiLabSoftwareBench {
    pub fn new() -> Self {
        let mut s = Self {
            taffy: TaffyTree::with_capacity(512),
            scene: Scene::new(),
            text: TextEngine::new(),
            sw: SoftwareRenderer::new(VP_W as u32, VP_H as u32).expect("valid pixmap"),
        };
        // Warmup text cache giống như steady-state UI thực tế.
        build_dashboard_500_scene(&mut s.taffy, &mut s.scene);
        s.sw.render_scene(&s.scene, &mut s.text, 1.0);
        s
    }

    pub fn render_virtual_table_100k_x8(&mut self) -> usize {
        let cells = build_virtual_table_scene(&mut self.taffy, &mut self.scene, 100_000, 12_000.0);
        self.sw.render_scene(&self.scene, &mut self.text, 1.0);
        cells
    }

    pub fn render_dashboard_500(&mut self) -> usize {
        let n = build_dashboard_500_scene(&mut self.taffy, &mut self.scene);
        self.sw.render_scene(&self.scene, &mut self.text, 1.0);
        n
    }
}

/// 2 & 4 (GPU `wgpu 30`): chạy cùng `Scene` + tái sử dụng `TaffyTree` trên GPU offscreen thật (SDF + Glyph Atlas).
pub struct UiLabGpuBench {
    taffy: TaffyTree<()>,
    scene: Scene,
    text: TextEngine,
    gpu: GpuOffscreenRenderer,
}

impl UiLabGpuBench {
    pub fn try_new() -> Result<Self, String> {
        let mut g = Self {
            taffy: TaffyTree::with_capacity(512),
            scene: Scene::new(),
            text: TextEngine::new(),
            gpu: GpuOffscreenRenderer::try_new(VP_W as u32, VP_H as u32)?,
        };
        build_dashboard_500_scene(&mut g.taffy, &mut g.scene);
        g.gpu.render_scene(&g.scene, &mut g.text, 1.0);
        Ok(g)
    }

    pub fn adapter_name(&self) -> &str {
        self.gpu.adapter_name()
    }

    pub fn render_virtual_table_100k_x8(&mut self) -> usize {
        let _ = build_virtual_table_scene(&mut self.taffy, &mut self.scene, 100_000, 12_000.0);
        self.gpu.render_scene(&self.scene, &mut self.text, 1.0)
    }

    pub fn render_dashboard_500(&mut self) -> usize {
        let _ = build_dashboard_500_scene(&mut self.taffy, &mut self.scene);
        self.gpu.render_scene(&self.scene, &mut self.text, 1.0)
    }
}

/// 3. Build WAI-ARIA 1.2 `SemanticsTree` + `audit_semantics_tree()` + `AccessKit::TreeUpdate`.
pub fn build_semantics_tree(widget_count: usize) -> SemanticsTree {
    let mut tree = SemanticsTree::new(NodeId(0)).with_focus(Some(NodeId(1)));
    let children: Vec<NodeId> = (1..=widget_count as u64).map(NodeId).collect();
    tree.push(SemanticsNode::new(NodeId(0), Role::Window, "Bench Window").with_children(children));

    for i in 0..widget_count {
        let id = NodeId(i as u64 + 1);
        let bounds = Rect {
            x: 16.0,
            y: 16.0 + i as f64 * 32.0,
            width: 240.0,
            height: 28.0,
        };
        let node = match i % 3 {
            0 => SemanticsNode::new(id, Role::Button, format!("Action {i}")).with_bounds(bounds),
            1 => SemanticsNode::new(id, Role::CheckBox, format!("Option {i}"))
                .with_bounds(bounds)
                .with_checked(if i % 2 == 0 {
                    CheckedState::Checked
                } else {
                    CheckedState::Unchecked
                }),
            _ => SemanticsNode::new(id, Role::Slider, format!("Slider {i}"))
                .with_bounds(bounds)
                .with_numeric((i % 100) as f64, 0.0, 100.0, 1.0)
                .with_orientation(Orientation::Horizontal),
        };
        tree.push(node);
    }
    tree
}

pub fn run_a11y_pipeline(widget_count: usize) -> usize {
    let tree = build_semantics_tree(widget_count);
    let violations = audit_semantics_tree(&tree);
    debug_assert!(violations.is_empty());
    let update = to_tree_update(&tree, 2.0);
    update.nodes.len()
}

pub fn run_agent_snapshot(widget_count: usize) -> usize {
    let tree = build_semantics_tree(widget_count);
    let snap = uicraft_agent::snapshot_tree(&tree);
    snap.components.len()
}

/// Kết quả đo Wave 8 Pha 8.4: 100k-line CodeEditor (`Rope` + `LineLayoutCache` + Exact Pixel Damage).
#[derive(Debug, Clone, Copy)]
pub struct UiLabTextBenchResult {
    pub rope_edit_ns: f64,
    pub typing_cpu_us: f64,
    pub typing_gpu_us: Option<f64>,
    pub caret_blink_cpu_us: f64,
    pub caret_blink_gpu_us: Option<f64>,
    pub scroll_cpu_us: f64,
    pub scroll_gpu_us: Option<f64>,
    pub line_cache_hit_rate_pct: f64,
    pub caret_damage_area_px: u64,
}

fn generate_100k_rust_doc() -> String {
    use std::fmt::Write;
    let mut s = String::with_capacity(5_200_000);
    for i in 0..100_000usize {
        if i > 0 {
            s.push('\n');
        }
        let _ = write!(
            s,
            "pub fn item_{i:06}(val: u64) -> u64 {{ val + {i} }} // Dòng #{i}"
        );
    }
    s
}

pub(crate) fn render_code_editor_scene_pub(
    scene: &mut Scene,
    engine: &mut TextEngine,
    editor: &uicraft_primitives::CodeEditor,
    caret_visible: bool,
) {
    render_code_editor_scene(scene, engine, editor, caret_visible);
}

fn render_code_editor_scene(
    scene: &mut Scene,
    engine: &mut TextEngine,
    editor: &uicraft_primitives::CodeEditor,
    caret_visible: bool,
) {
    use uicraft_primitives::{RustSyntaxHighlighter, SyntaxHighlighter, SyntaxTokenKind};
    use uicraft_runtime::{
        FontFamily, TextRun, VirtualCodeLine, VirtualCodePaintStyle, paint_virtual_code_lines,
    };

    scene.clear_commands();
    let mut cx = PaintCx::new(
        Size {
            width: VP_W,
            height: VP_H,
        },
        scene,
    );
    cx.clear(15, 23, 42);

    let viewport = Rect {
        x: 0.0,
        y: 0.0,
        width: VP_W,
        height: VP_H,
    };
    let vis = editor.visible_lines(VP_H, 1);
    let mut hl = RustSyntaxHighlighter;
    let lines: Vec<VirtualCodeLine> = vis
        .into_iter()
        .map(|vl| {
            let spans = hl.highlight_line(vl.line_index, &vl.text);
            let runs = spans
                .into_iter()
                .map(|sp| {
                    let rgb = match sp.kind {
                        SyntaxTokenKind::Keyword => (192, 132, 252),
                        SyntaxTokenKind::TypeName => (56, 189, 248),
                        SyntaxTokenKind::Function => (96, 165, 250),
                        SyntaxTokenKind::StringLit => (74, 222, 128),
                        SyntaxTokenKind::NumberLit => (251, 146, 60),
                        SyntaxTokenKind::Comment => (148, 163, 184),
                        SyntaxTokenKind::Macro => (250, 204, 21),
                        SyntaxTokenKind::Attribute => (244, 114, 182),
                        SyntaxTokenKind::Operator => (148, 163, 184),
                        SyntaxTokenKind::Plain => (248, 250, 252),
                    };
                    TextRun::new(
                        vl.text[sp.start..sp.end].to_string(),
                        TextStyle::new(13.0, rgb).family(FontFamily::Monospace),
                    )
                })
                .collect();
            VirtualCodeLine {
                line_index: vl.line_index,
                byte_start: vl.byte_start,
                byte_end: vl.byte_end,
                text: vl.text,
                runs,
            }
        })
        .collect();

    let cursors: Vec<(usize, usize)> = editor
        .cursors()
        .iter()
        .map(|c| (c.anchor, c.head))
        .collect();
    let style = VirtualCodePaintStyle {
        font_style: TextStyle::new(13.0, (248, 250, 252)).family(FontFamily::Monospace),
        line_height: editor.line_height(),
        show_line_numbers: true,
        gutter_width: 64.0,
        gutter_bg: Color::from_rgb8(17, 24, 39),
        line_number_rgb: (100, 116, 139),
        active_line_bg: Color::from_rgba8(59, 130, 246, 28),
        selection_color: Color::from_rgba8(59, 130, 246, 110),
        caret_color: Color::from_rgb8(56, 189, 248),
        caret_width: 2.0,
    };
    paint_virtual_code_lines(
        &mut cx,
        engine,
        viewport,
        &lines,
        editor.scroll_y(),
        &cursors,
        caret_visible,
        style,
        1.0,
    );
}

/// Chạy trọn bộ benchmark Wave 8 Pha 8.4 (100.000 dòng Rust) trên CPU (và tùy chọn GPU).
pub fn run_ui_lab_100k_editor_bench(iters: usize, include_gpu: bool) -> UiLabTextBenchResult {
    use std::time::Instant;
    use uicraft_behaviors::PlatformProfile;
    use uicraft_primitives::CodeEditor;

    let doc = generate_100k_rust_doc();
    let mut editor = CodeEditor::new(
        NodeId(1),
        &doc,
        PlatformProfile::WindowsLinux,
        Size {
            width: VP_W,
            height: VP_H,
        },
        20.0,
    );
    editor.set_focused(true);
    let mid_byte = editor.rope().line_to_byte(50_010) + 12;
    editor.scroll_to_line(50_000);
    editor.set_primary_cursor(mid_byte, false);

    // 1. Pure Rope O(log N) edit throughput (insert + backspace)
    let rope_iters = 5_000usize;
    let t0 = Instant::now();
    for _ in 0..rope_iters {
        editor.insert_text("x");
        editor.backspace();
    }
    let rope_edit_ns = t0.elapsed().as_nanos() as f64 / (rope_iters * 2) as f64;

    let mut engine = TextEngine::new();
    let mut scene = Scene::new();
    let mut tracker = DamageTracker::new();
    let mut sw = SoftwareRenderer::new(VP_W as u32, VP_H as u32).expect("sw");

    // Warmup frame
    render_code_editor_scene(&mut scene, &mut engine, &editor, true);
    let d_init = tracker.diff_and_commit(&scene, VP_W as u32, VP_H as u32, 1.0);
    sw.render_scene_damaged(&scene, &d_init, &mut engine, 1.0);

    // 2. Typing latency (CPU Partial Damage + LineLayoutCache)
    let hits_start = engine.line_cache_hits();
    let misses_start = engine.line_cache_misses();
    let t_type_cpu = Instant::now();
    for i in 0..iters {
        if i % 2 == 0 {
            editor.insert_text("a");
        } else {
            editor.backspace();
        }
        render_code_editor_scene(&mut scene, &mut engine, &editor, true);
        let dmg = tracker.diff_and_commit(&scene, VP_W as u32, VP_H as u32, 1.0);
        sw.render_scene_damaged(&scene, &dmg, &mut engine, 1.0);
    }
    let typing_cpu_us = t_type_cpu.elapsed().as_secs_f64() * 1e6 / iters as f64;
    let dh = engine.line_cache_hits() - hits_start;
    let dm = engine.line_cache_misses() - misses_start;
    let line_cache_hit_rate_pct = if dh + dm > 0 {
        (dh as f64 / (dh + dm) as f64) * 100.0
    } else {
        100.0
    };

    // 3. Caret blink latency (CPU Exact Pixel Damage ~2px!)
    let mut caret_damage_area_px = 0u64;
    let t_blink_cpu = Instant::now();
    for i in 0..iters {
        let vis = i % 2 == 0;
        render_code_editor_scene(&mut scene, &mut engine, &editor, vis);
        let dmg = tracker.diff_and_commit(&scene, VP_W as u32, VP_H as u32, 1.0);
        if let Some(rects) = dmg.partial_rects() {
            caret_damage_area_px = rects.iter().map(|r| r.area()).sum();
        }
        sw.render_scene_damaged(&scene, &dmg, &mut engine, 1.0);
    }
    let caret_blink_cpu_us = t_blink_cpu.elapsed().as_secs_f64() * 1e6 / iters as f64;

    // 4. Scroll 100k-line document (CPU)
    let t_scroll_cpu = Instant::now();
    for i in 0..iters {
        editor.scroll_to_line(10_000 + (i * 3) % 80_000);
        render_code_editor_scene(&mut scene, &mut engine, &editor, true);
        let dmg = tracker.diff_and_commit(&scene, VP_W as u32, VP_H as u32, 1.0);
        sw.render_scene_damaged(&scene, &dmg, &mut engine, 1.0);
    }
    let scroll_cpu_us = t_scroll_cpu.elapsed().as_secs_f64() * 1e6 / iters as f64;

    // 5. GPU Offscreen benchmarks (Typing, Caret Blink, Scroll)
    let (typing_gpu_us, caret_blink_gpu_us, scroll_gpu_us) = if include_gpu
        && let Ok(mut gpu) = GpuOffscreenRenderer::try_new(VP_W as u32, VP_H as u32)
    {
        editor.scroll_to_line(50_000);
        editor.set_primary_cursor(mid_byte, false);
        let mut gpu_tracker = DamageTracker::new();
        render_code_editor_scene(&mut scene, &mut engine, &editor, true);
        let d0 = gpu_tracker.diff_and_commit(&scene, VP_W as u32, VP_H as u32, 1.0);
        let _ = gpu.render_scene_damaged(&scene, &d0, &mut engine, 1.0);

        let tg1 = Instant::now();
        for i in 0..iters {
            if i % 2 == 0 {
                editor.insert_text("a");
            } else {
                editor.backspace();
            }
            render_code_editor_scene(&mut scene, &mut engine, &editor, true);
            let dmg = gpu_tracker.diff_and_commit(&scene, VP_W as u32, VP_H as u32, 1.0);
            let _ = gpu.render_scene_damaged(&scene, &dmg, &mut engine, 1.0);
        }
        let ty_gpu = tg1.elapsed().as_secs_f64() * 1e6 / iters as f64;

        let tg2 = Instant::now();
        for i in 0..iters {
            render_code_editor_scene(&mut scene, &mut engine, &editor, i % 2 == 0);
            let dmg = gpu_tracker.diff_and_commit(&scene, VP_W as u32, VP_H as u32, 1.0);
            let _ = gpu.render_scene_damaged(&scene, &dmg, &mut engine, 1.0);
        }
        let bl_gpu = tg2.elapsed().as_secs_f64() * 1e6 / iters as f64;

        let tg3 = Instant::now();
        for i in 0..iters {
            editor.scroll_to_line(10_000 + (i * 3) % 80_000);
            render_code_editor_scene(&mut scene, &mut engine, &editor, true);
            let dmg = gpu_tracker.diff_and_commit(&scene, VP_W as u32, VP_H as u32, 1.0);
            let _ = gpu.render_scene_damaged(&scene, &dmg, &mut engine, 1.0);
        }
        let sc_gpu = tg3.elapsed().as_secs_f64() * 1e6 / iters as f64;
        (Some(ty_gpu), Some(bl_gpu), Some(sc_gpu))
    } else {
        (None, None, None)
    };

    UiLabTextBenchResult {
        rope_edit_ns,
        typing_cpu_us,
        typing_gpu_us,
        caret_blink_cpu_us,
        caret_blink_gpu_us,
        scroll_cpu_us,
        scroll_gpu_us,
        line_cache_hit_rate_pct,
        caret_damage_area_px,
    }
}
