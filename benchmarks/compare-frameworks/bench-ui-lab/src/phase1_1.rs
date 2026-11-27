//! Phase 1.1 — Symmetric, Fair Benchmark Suite for `UICraft` (CPU `tiny-skia` & GPU `wgpu`).
//!
//! Đối xứng 1-1 với `bench-gpui::phase1_1` trên toàn bộ B2–B9:
//! - Dùng nhãn pre-allocated (không tạo `String` rác mỗi frame giống `SharedString` của GPUI).
//! - Trả từng mẫu thời gian `Vec<f64>` (µs) để tính chính xác `median`, `p95`, `p99`.
//! - Đo thật cả `SoftwareRenderer` (`[FULL-CPU-PIXEL]`) và `GpuOffscreenRenderer` (`[FULL-GPU-SYNC]`).

use std::borrow::Cow;
use std::time::Instant;

use taffy::prelude::*;
use uicraft_agent::{AgentObserver, snapshot_tree};
use uicraft_behaviors::{
    CheckedState, InputEvent, Key, KeyChord, Modifiers, NodeId, Orientation, PlatformProfile, Rect,
    Role, ScrollModel, SelectionMode, SemanticsNode, SemanticsTree, ShortcutBinding, ShortcutId,
    ShortcutRegistry, Size, Spring, SpringConfig, TimerId, Timestamp, audit_semantics_tree,
};
use uicraft_primitives::{CodeEditor, Listbox, ListboxItem, ScrollArea, VirtualList};
use uicraft_runtime::a11y::to_tree_update;
use uicraft_runtime::{
    BoxStyle, Color, DamageTracker, GpuOffscreenRenderer, PaintCx, PartSpec, Scene,
    SoftwareRenderer, Style as UiStyle, TextAlign, TextEngine, TextStyle, UnstyledTree,
};

const VP_W: f64 = 1280.0;
const VP_H: f64 = 720.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiCraftBackend {
    Cpu,
    Gpu,
}

#[allow(clippy::large_enum_variant)]
enum Renderer {
    Cpu(SoftwareRenderer),
    Gpu(GpuOffscreenRenderer),
}

impl Renderer {
    fn new(backend: UiCraftBackend) -> Self {
        match backend {
            UiCraftBackend::Cpu => {
                Self::Cpu(SoftwareRenderer::new(VP_W as u32, VP_H as u32).expect("sw renderer"))
            }
            UiCraftBackend::Gpu => Self::Gpu(
                GpuOffscreenRenderer::try_new(VP_W as u32, VP_H as u32)
                    .expect("gpu offscreen renderer"),
            ),
        }
    }

    fn render_full(&mut self, scene: &Scene, engine: &mut TextEngine) {
        match self {
            Self::Cpu(sw) => {
                sw.render_scene(scene, engine, 1.0);
            }
            Self::Gpu(gpu) => {
                let _ = gpu.render_scene(scene, engine, 1.0);
            }
        }
    }

    fn render_damaged(
        &mut self,
        scene: &Scene,
        tracker: &mut DamageTracker,
        engine: &mut TextEngine,
    ) -> u64 {
        let dmg = tracker.diff_and_commit(scene, VP_W as u32, VP_H as u32, 1.0);
        let area = dmg
            .partial_rects()
            .map_or((VP_W * VP_H) as u64, |rs| rs.iter().map(|r| r.area()).sum());
        match self {
            Self::Cpu(sw) => {
                sw.render_scene_damaged(scene, &dmg, engine, 1.0);
            }
            Self::Gpu(gpu) => {
                let _ = gpu.render_scene_damaged(scene, &dmg, engine, 1.0);
            }
        }
        area
    }
}

// ============================================================================
// B2: Input Dispatch (100 ArrowDown) + Shortcut Chord Dispatch (100 `g -> d`)
// ============================================================================

pub fn bench_uicraft_b2_input_100(samples: usize) -> Vec<f64> {
    let items = (0..100).map(|i| ListboxItem {
        id: NodeId(i as u64 + 1),
        label: format!("Mục #{i}"),
        disabled: false,
    });
    let mut listbox = Listbox::new(items, SelectionMode::Single, TimerId(1));
    let ev = InputEvent::KeyDown {
        key: Key::ArrowDown,
        repeat: false,
        modifiers: Modifiers::default(),
    };
    listbox.handle_event(&ev, Timestamp(0));

    let mut out = Vec::with_capacity(samples);
    for s in 0..samples {
        let t0 = Instant::now();
        for i in 0..100 {
            let _ = listbox.handle_event(&ev, Timestamp(((s * 100 + i) * 16) as u64));
        }
        let _ = std::hint::black_box(listbox.focused());
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

pub fn bench_uicraft_b2_chord_100(samples: usize) -> Vec<f64> {
    let mut reg = ShortcutRegistry::new(PlatformProfile::WindowsLinux, TimerId(2));
    reg.register(ShortcutBinding {
        id: ShortcutId(1),
        sequence: vec![
            KeyChord::plain(Key::Character("g".into())),
            KeyChord::plain(Key::Character("d".into())),
        ],
        allow_in_text_input: false,
    });
    let kg = Key::Character("g".into());
    let kd = Key::Character("d".into());
    let mods = Modifiers::default();

    let mut out = Vec::with_capacity(samples);
    for s in 0..samples {
        let t0 = Instant::now();
        let mut hits = 0usize;
        for i in 0..100 {
            let base = ((s * 100 + i) * 40) as u64;
            let _ = reg.handle_key_down(&kg, mods, false, false, Timestamp(base));
            let eff = reg.handle_key_down(&kd, mods, false, false, Timestamp(base + 10));
            if !eff.is_empty() {
                hits += 1;
            }
        }
        let _ = std::hint::black_box(hits);
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

// ============================================================================
// B3: Dashboard Full Redraw (500 & 2,000 widgets — 100% dynamic mutation)
// ============================================================================

fn build_dashboard_scene(
    taffy: &mut TaffyTree<()>,
    scene: &mut Scene,
    labels: &[String],
    flip: usize,
    hovered: Option<usize>,
) {
    let viewport = Size {
        width: VP_W,
        height: VP_H,
    };
    taffy.clear();
    let mut leaves = Vec::with_capacity(labels.len());
    for _ in 0..labels.len() {
        leaves.push(
            taffy
                .new_leaf(Style {
                    size: taffy::Size {
                        width: Dimension::length(118.0),
                        height: Dimension::length(34.0),
                    },
                    margin: taffy::Rect::length(4.0),
                    ..Default::default()
                })
                .unwrap(),
        );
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
    let text_style = TextStyle::new(12.5, (248, 250, 252)).bold(true);
    for (i, (&leaf, lbl)) in leaves.iter().zip(labels.iter()).enumerate() {
        let lay = taffy.layout(leaf).unwrap();
        let r = Rect {
            x: lay.location.x as f64,
            y: lay.location.y as f64,
            width: lay.size.width as f64,
            height: lay.size.height as f64,
        };
        let fill = if hovered == Some(i) {
            Color::from_rgba8(59, 130, 246, 255)
        } else if (i + flip).is_multiple_of(2) {
            Color::from_rgba8(30, 58, 138, 255)
        } else {
            Color::from_rgba8(30, 41, 59, 255)
        };
        cx.fill_rounded_rect(r, 8.0, fill);
        cx.stroke_rounded_rect(r, 8.0, 1.5, Color::from_rgba8(71, 85, 105, 255));
        cx.draw_text_centered(r, lbl, text_style);
    }
    cx.pop_clip();
}

pub fn bench_uicraft_b3_dashboard_full(
    backend: UiCraftBackend,
    count: usize,
    samples: usize,
) -> Vec<f64> {
    let labels_a: Vec<String> = (0..count).map(|i| format!("Nút #{i:04}")).collect();
    let labels_b: Vec<String> = (0..count).map(|i| format!("Mục #{i:04}")).collect();
    let mut taffy = TaffyTree::new();
    let mut scene = Scene::new();
    let mut engine = TextEngine::new();
    let mut renderer = Renderer::new(backend);

    // Warmup
    build_dashboard_scene(&mut taffy, &mut scene, &labels_a, 0, None);
    renderer.render_full(&scene, &mut engine);

    let mut out = Vec::with_capacity(samples);
    for step in 1..=samples {
        let labels = if step % 2 == 0 { &labels_a } else { &labels_b };
        let t0 = Instant::now();
        build_dashboard_scene(&mut taffy, &mut scene, labels, step % 2, None);
        renderer.render_full(&scene, &mut engine);
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

// ============================================================================
// B4: Partial Single-Widget Update (500 / 2,000 / 5,000 widgets — Exact Pixel Damage!)
// ============================================================================

pub fn bench_uicraft_b4_partial(
    backend: UiCraftBackend,
    count: usize,
    samples: usize,
) -> (Vec<f64>, u64) {
    let labels: Vec<String> = (0..count).map(|i| format!("Nút #{i:04}")).collect();
    let mut taffy = TaffyTree::new();
    let mut scene = Scene::new();
    let mut tracker = DamageTracker::new();
    let mut engine = TextEngine::new();
    let mut renderer = Renderer::new(backend);

    build_dashboard_scene(&mut taffy, &mut scene, &labels, 0, None);
    let _ = renderer.render_damaged(&scene, &mut tracker, &mut engine);

    let target = (count / 2).min(40);
    let mut last_area = 0u64;
    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let hovered = if step % 2 == 0 { Some(target) } else { None };
        let t0 = Instant::now();
        build_dashboard_scene(&mut taffy, &mut scene, &labels, 0, hovered);
        last_area = renderer.render_damaged(&scene, &mut tracker, &mut engine);
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    (out, last_area)
}

// ============================================================================
// B5: Virtualized Table 100,000 × 8 with Active Scrolling
// ============================================================================

pub fn bench_uicraft_b5_vtable_100k_scroll(backend: UiCraftBackend, samples: usize) -> Vec<f64> {
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    let mut scene = Scene::new();
    let mut engine = TextEngine::new();
    let mut renderer = Renderer::new(backend);
    let viewport = Size {
        width: VP_W,
        height: VP_H,
    };
    let row_h = 30.0;
    let col_w = VP_W / 8.0;
    let total_rows = 100_000usize;
    let text_style = TextStyle::new(13.0, (226, 232, 240));

    let mut draw_at = |target_row: usize| {
        let content = Size {
            width: VP_W,
            height: total_rows as f64 * row_h,
        };
        let mut area = ScrollArea::new(NodeId(1), NodeId(2), viewport, content);
        let _ = area.handle_event(
            &InputEvent::PointerWheel {
                delta_x: 0.0,
                delta_y: -(target_row as f64 * row_h),
                target: Some(NodeId(1)),
            },
            viewport.height,
        );
        let range = area.visible_range(total_rows, row_h, viewport.height, 1);

        taffy.clear();
        let mut rows = Vec::with_capacity(range.len());
        for _ in range.clone() {
            rows.push(
                taffy
                    .new_leaf(Style {
                        size: taffy::Size {
                            width: Dimension::percent(1.0),
                            height: Dimension::length(row_h as f32),
                        },
                        ..Default::default()
                    })
                    .unwrap(),
            );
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
        let mut cx = PaintCx::new(viewport, &mut scene);
        cx.clear(15, 23, 42);
        cx.push_clip(Rect {
            x: 0.0,
            y: 0.0,
            width: VP_W,
            height: VP_H,
        });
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
        renderer.render_full(&scene, &mut engine);
    };

    draw_at(0);
    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let target_row = (step * 47) % 99_000;
        let t0 = Instant::now();
        draw_at(target_row);
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

// ============================================================================
// B6: Variable-Height List (10,000 items — Prefix-Sum O(log N) over ScrollModel)
// ============================================================================

pub fn bench_uicraft_b6_varlist_10k(backend: UiCraftBackend, samples: usize) -> Vec<f64> {
    let count = 10_000usize;
    let labels: Vec<String> = (0..count)
        .map(|i| format!("Tin nhắn #{i:05} — Chiều cao biến thiên"))
        .collect();
    let mut prefix = Vec::with_capacity(count + 1);
    prefix.push(0.0f64);
    let mut acc = 0.0f64;
    for i in 0..count {
        let h = match i % 3 {
            0 => 32.0,
            1 => 56.0,
            _ => 88.0,
        };
        acc += h;
        prefix.push(acc);
    }

    let viewport = Size {
        width: VP_W,
        height: VP_H,
    };
    let mut scroll = ScrollModel::new(
        NodeId(1),
        viewport,
        Size {
            width: VP_W,
            height: acc,
        },
    );
    let mut scene = Scene::new();
    let mut engine = TextEngine::new();
    let mut renderer = Renderer::new(backend);
    let text_style = TextStyle::new(13.0, (226, 232, 240));

    let mut draw_at = |item_ix: usize| {
        let target_y = prefix[item_ix];
        let dy = target_y - scroll.offset_y();
        scroll.scroll_by(0.0, dy);
        let y0 = scroll.offset_y();
        let y1 = y0 + VP_H + 64.0;
        let start = prefix.partition_point(|&p| p <= y0).saturating_sub(1);
        let end = prefix.partition_point(|&p| p < y1).min(count);

        scene.clear_commands();
        let mut cx = PaintCx::new(viewport, &mut scene);
        cx.clear(15, 23, 42);
        cx.push_clip(Rect {
            x: 0.0,
            y: 0.0,
            width: VP_W,
            height: VP_H,
        });
        for ix in start..end {
            let top = prefix[ix] - y0;
            let h = prefix[ix + 1] - prefix[ix];
            let r = Rect {
                x: 0.0,
                y: top,
                width: VP_W,
                height: h,
            };
            let bg = if ix % 2 == 0 {
                Color::from_rgba8(30, 41, 59, 255)
            } else {
                Color::from_rgba8(24, 33, 47, 255)
            };
            cx.fill_rounded_rect(r, 0.0, bg);
            cx.stroke_rounded_rect(r, 0.0, 1.0, Color::from_rgba8(51, 65, 85, 255));
            cx.draw_text_left(
                Rect {
                    x: 12.0,
                    y: top + 6.0,
                    width: VP_W - 24.0,
                    height: h - 12.0,
                },
                &labels[ix],
                text_style,
            );
        }
        cx.pop_clip();
        renderer.render_full(&scene, &mut engine);
    };

    draw_at(0);
    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let item_ix = (step * 37) % 9_800;
        let t0 = Instant::now();
        draw_at(item_ix);
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

// ============================================================================
// B7: 100k-Line CodeEditor (Typing, Caret Blink, Scroll) with per-sample stats
// ============================================================================

#[derive(Debug, Clone)]
pub struct UiCraftEditorSamples {
    pub typing_us: Vec<f64>,
    pub caret_blink_us: Vec<f64>,
    pub scroll_us: Vec<f64>,
    pub caret_damage_area_px: u64,
}

pub fn bench_uicraft_b7_editor_100k(
    backend: UiCraftBackend,
    samples: usize,
) -> UiCraftEditorSamples {
    use std::fmt::Write;
    let mut doc = String::with_capacity(100_000 * 64);
    for i in 0..100_000usize {
        let _ = writeln!(
            doc,
            "pub fn item_{i:06}(val: u64) -> u64 {{ val + {i} }} // Dòng #{i}"
        );
    }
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

    let mut engine = TextEngine::new();
    let mut scene = Scene::new();
    let mut tracker = DamageTracker::new();
    let mut renderer = Renderer::new(backend);

    // Warmup
    crate::render_code_editor_scene_pub(&mut scene, &mut engine, &editor, true);
    let _ = renderer.render_damaged(&scene, &mut tracker, &mut engine);

    let mut typing_us = Vec::with_capacity(samples);
    for i in 0..samples {
        let t0 = Instant::now();
        if i % 2 == 0 {
            editor.insert_text("a");
        } else {
            editor.backspace();
        }
        crate::render_code_editor_scene_pub(&mut scene, &mut engine, &editor, true);
        let _ = renderer.render_damaged(&scene, &mut tracker, &mut engine);
        typing_us.push(t0.elapsed().as_secs_f64() * 1e6);
    }

    let mut caret_damage_area_px = 0u64;
    let mut caret_blink_us = Vec::with_capacity(samples);
    for i in 0..samples {
        let t0 = Instant::now();
        crate::render_code_editor_scene_pub(&mut scene, &mut engine, &editor, i % 2 == 0);
        caret_damage_area_px = renderer.render_damaged(&scene, &mut tracker, &mut engine);
        caret_blink_us.push(t0.elapsed().as_secs_f64() * 1e6);
    }

    let mut scroll_us = Vec::with_capacity(samples);
    for i in 0..samples {
        let t0 = Instant::now();
        editor.scroll_to_line(10_000 + (i * 3) % 80_000);
        crate::render_code_editor_scene_pub(&mut scene, &mut engine, &editor, true);
        let _ = renderer.render_damaged(&scene, &mut tracker, &mut engine);
        scroll_us.push(t0.elapsed().as_secs_f64() * 1e6);
    }

    UiCraftEditorSamples {
        typing_us,
        caret_blink_us,
        scroll_us,
        caret_damage_area_px,
    }
}

// ============================================================================
// B8: Accessibility (`AccessKit` + 16-Rule WAI-ARIA Audit) + AI-Agent (`snapshot` & `observe`)
// ============================================================================

fn build_semantics_tree(count: usize, tick: usize, labels: &[String]) -> SemanticsTree {
    let mut tree = SemanticsTree::new(NodeId(0)).with_focus(Some(NodeId(1)));
    let children: Vec<NodeId> = (1..=count as u64).map(NodeId).collect();
    tree.push(
        SemanticsNode::new(NodeId(0), Role::Window, "Dashboard Controls")
            .with_bounds(Rect {
                x: 0.0,
                y: 0.0,
                width: VP_W,
                height: VP_H,
            })
            .with_children(children),
    );
    for (idx, lbl) in labels.iter().enumerate() {
        let id = NodeId(idx as u64 + 1);
        let b = Rect {
            x: ((idx % 10) * 105) as f64,
            y: ((idx / 10) * 32) as f64,
            width: 100.0,
            height: 28.0,
        };
        let node = match idx % 3 {
            0 => SemanticsNode::new(id, Role::Button, Cow::Owned(lbl.clone())).with_bounds(b),
            1 => SemanticsNode::new(id, Role::CheckBox, Cow::Owned(lbl.clone()))
                .with_bounds(b)
                .with_checked(if (idx + tick).is_multiple_of(2) {
                    CheckedState::Checked
                } else {
                    CheckedState::Unchecked
                }),
            _ => SemanticsNode::new(id, Role::Slider, Cow::Owned(lbl.clone()))
                .with_bounds(b)
                .with_numeric(((idx + tick) % 100) as f64, 0.0, 100.0, 1.0)
                .with_orientation(Orientation::Horizontal),
        };
        tree.push(node);
    }
    tree
}

pub fn bench_uicraft_b8_a11y(count: usize, samples: usize) -> (Vec<f64>, usize) {
    let labels: Vec<String> = (0..count).map(|i| format!("Control #{i:03}")).collect();
    let mut node_count = 0usize;
    let mut out = Vec::with_capacity(samples);
    for step in 1..=samples {
        let t0 = Instant::now();
        let tree = build_semantics_tree(count, step, &labels);
        let violations = audit_semantics_tree(&tree);
        debug_assert!(violations.is_empty());
        let update = to_tree_update(&tree, 1.0);
        node_count = update.nodes.len();
        let _ = std::hint::black_box(&update);
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    (out, node_count)
}

pub fn bench_uicraft_b8_agent_snapshot_and_observe(
    count: usize,
    samples: usize,
) -> (Vec<f64>, Vec<f64>, usize, usize) {
    let labels: Vec<String> = (0..count).map(|i| format!("Control #{i:03}")).collect();
    let mut snap_us = Vec::with_capacity(samples);
    let mut snap_bytes = 0usize;
    for step in 1..=samples {
        let tree = build_semantics_tree(count, step, &labels);
        let t0 = Instant::now();
        let snap = snapshot_tree(&tree);
        let json = serde_json::to_string(&snap).unwrap();
        snap_bytes = json.len();
        let _ = std::hint::black_box(json);
        snap_us.push(t0.elapsed().as_secs_f64() * 1e6);
    }

    // Observe delta (1 control value changes between frames!)
    let mut observer = AgentObserver::new();
    let base_tree = build_semantics_tree(count, 0, &labels);
    let _ = observer.observe_tree(&base_tree);

    let mut obs_us = Vec::with_capacity(samples);
    let mut delta_bytes = 0usize;
    for step in 1..=samples {
        let mut tree = build_semantics_tree(count, 0, &labels);
        if let Some(n) = tree.nodes.get_mut(3) {
            n.value = Some((step % 100) as f64);
        }
        let t0 = Instant::now();
        let delta = observer.observe_tree(&tree);
        let json = serde_json::to_string(&delta).unwrap();
        delta_bytes = json.len();
        let _ = std::hint::black_box(json);
        obs_us.push(t0.elapsed().as_secs_f64() * 1e6);
    }

    (snap_us, obs_us, snap_bytes, delta_bytes)
}

// ============================================================================
// B9: 120 FPS Animation (100 concurrent springs) + Tree Churn (500 nodes)
// ============================================================================

pub fn bench_uicraft_b9_springs_100(backend: UiCraftBackend, samples: usize) -> Vec<f64> {
    let viewport = Size {
        width: VP_W,
        height: VP_H,
    };
    let mut springs: Vec<Spring> = (0..100)
        .map(|_| Spring::new(0.0, SpringConfig::snappy(), Timestamp(0)))
        .collect();
    let mut scene = Scene::new();
    let mut engine = TextEngine::new();
    let mut renderer = Renderer::new(backend);

    // Warmup
    {
        scene.clear_commands();
        let mut cx = PaintCx::new(viewport, &mut scene);
        cx.clear(15, 23, 42);
        renderer.render_full(&scene, &mut engine);
    }

    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let now = Timestamp(((step + 1) * 8) as u64);
        let target = if (step / 30) % 2 == 0 {
            24.0f32
        } else {
            0.0f32
        };
        let t0 = Instant::now();
        for s in &mut springs {
            s.set_target(target, now);
            s.step_to(now);
        }
        scene.clear_commands();
        let mut cx = PaintCx::new(viewport, &mut scene);
        cx.clear(15, 23, 42);
        let fill = Color::from_rgb8(37, 99, 235);
        for (i, s) in springs.iter().enumerate() {
            let row = (i / 10) as f64;
            let col = (i % 10) as f64;
            cx.fill_rounded_rect(
                Rect {
                    x: col * 120.0 + s.value() as f64,
                    y: row * 68.0 + 12.0,
                    width: 90.0,
                    height: 44.0,
                },
                8.0,
                fill,
            );
        }
        renderer.render_full(&scene, &mut engine);
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

pub fn bench_uicraft_b9_tree_churn_500(backend: UiCraftBackend, samples: usize) -> Vec<f64> {
    let labels: Vec<String> = (0..500).map(|i| format!("Item #{i:03}")).collect();
    let viewport = Size {
        width: VP_W,
        height: VP_H,
    };
    let mut taffy: TaffyTree<()> = TaffyTree::new();
    let mut scene = Scene::new();
    let mut engine = TextEngine::new();
    let mut renderer = Renderer::new(backend);
    let text_style = TextStyle::new(12.0, (248, 250, 252));

    let mut draw_mode = |mode_a: bool| {
        taffy.clear();
        let mut leaves = Vec::with_capacity(500);
        if mode_a {
            for _ in 0..500 {
                leaves.push(
                    taffy
                        .new_leaf(Style {
                            size: taffy::Size {
                                width: Dimension::length(110.0),
                                height: Dimension::length(30.0),
                            },
                            margin: taffy::Rect::length(2.0),
                            ..Default::default()
                        })
                        .unwrap(),
                );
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
        } else {
            let mut rows = Vec::with_capacity(25);
            for _ in 0..25 {
                let mut row_children = Vec::with_capacity(20);
                for _ in 0..20 {
                    let l = taffy
                        .new_leaf(Style {
                            size: taffy::Size {
                                width: Dimension::length(62.0),
                                height: Dimension::length(26.0),
                            },
                            ..Default::default()
                        })
                        .unwrap();
                    row_children.push(l);
                    leaves.push(l);
                }
                rows.push(
                    taffy
                        .new_with_children(
                            Style {
                                display: Display::Flex,
                                flex_direction: FlexDirection::Row,
                                size: taffy::Size {
                                    width: Dimension::length(VP_W as f32),
                                    height: Dimension::length(28.0),
                                },
                                ..Default::default()
                            },
                            &row_children,
                        )
                        .unwrap(),
                );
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
        }

        scene.clear_commands();
        let mut cx = PaintCx::new(viewport, &mut scene);
        cx.clear(15, 23, 42);
        let fill = if mode_a {
            Color::from_rgb8(30, 58, 138)
        } else {
            Color::from_rgb8(30, 41, 59)
        };
        let radius = if mode_a { 6.0 } else { 4.0 };
        for (i, &leaf) in leaves.iter().enumerate() {
            let lay = taffy.layout(leaf).unwrap();
            let r = Rect {
                x: lay.location.x as f64,
                y: lay.location.y as f64,
                width: lay.size.width as f64,
                height: lay.size.height as f64,
            };
            cx.fill_rounded_rect(r, radius, fill);
            cx.draw_text_centered(r, &labels[i], text_style);
        }
        renderer.render_full(&scene, &mut engine);
    };

    draw_mode(true);
    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let t0 = Instant::now();
        draw_mode(step % 2 == 0);
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

// ============================================================================
// Gap-Fix Idiomatic Fast Paths (Phases G2–G4): Zero-Alloc Input, Retained Tree, VirtualList
// ============================================================================

/// B2 Zero-Alloc `Listbox::handle_event_into` (0 heap allocations per event!).
pub fn bench_uicraft_b2_input_100_into(samples: usize) -> Vec<f64> {
    let items = (0..100).map(|i| ListboxItem {
        id: NodeId(i as u64 + 1),
        label: format!("Mục #{i}"),
        disabled: false,
    });
    let mut listbox = Listbox::new(items, SelectionMode::Single, TimerId(1));
    let ev = InputEvent::KeyDown {
        key: Key::ArrowDown,
        repeat: false,
        modifiers: Modifiers::default(),
    };
    let mut effects = Vec::with_capacity(8);
    listbox.handle_event_into(&ev, Timestamp(0), &mut effects);

    let mut out = Vec::with_capacity(samples);
    for s in 0..samples {
        let t0 = Instant::now();
        for i in 0..100 {
            effects.clear();
            listbox.handle_event_into(&ev, Timestamp(((s * 100 + i) * 16) as u64), &mut effects);
        }
        let _ = std::hint::black_box(listbox.focused());
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

/// B4 Retained `UnstyledTree::update_part_style` (0 Taffy rebuild + 100% Exact Pixel Damage!).
pub fn bench_uicraft_b4_partial_retained(
    backend: UiCraftBackend,
    count: usize,
    samples: usize,
) -> (Vec<f64>, u64) {
    let labels: Vec<String> = (0..count).map(|i| format!("Nút #{i:04}")).collect();
    let viewport = Size {
        width: VP_W,
        height: VP_H,
    };
    let mut tree = UnstyledTree::new(NodeId(0), "Dashboard");
    let root_style = Style {
        display: Display::Flex,
        flex_wrap: FlexWrap::Wrap,
        size: taffy::Size {
            width: Dimension::length(VP_W as f32),
            height: Dimension::length(VP_H as f32),
        },
        padding: taffy::Rect::length(8.0),
        ..Default::default()
    };
    let cell_layout = Style {
        size: taffy::Size {
            width: Dimension::length(118.0),
            height: Dimension::length(34.0),
        },
        margin: taffy::Rect::length(4.0),
        ..Default::default()
    };
    let style_even = UiStyle::new().base(
        BoxStyle::new()
            .bg(Color::from_rgba8(30, 58, 138, 255))
            .border(1.5, Color::from_rgba8(71, 85, 105, 255))
            .radius(8.0)
            .text(12.5, true, (248, 250, 252))
            .text_align(TextAlign::Center),
    );
    let style_odd = UiStyle::new().base(
        BoxStyle::new()
            .bg(Color::from_rgba8(30, 41, 59, 255))
            .border(1.5, Color::from_rgba8(71, 85, 105, 255))
            .radius(8.0)
            .text(12.5, true, (248, 250, 252))
            .text_align(TextAlign::Center),
    );
    let style_hover = UiStyle::new().base(
        BoxStyle::new()
            .bg(Color::from_rgba8(59, 130, 246, 255))
            .border(1.5, Color::from_rgba8(71, 85, 105, 255))
            .radius(8.0)
            .text(12.5, true, (248, 250, 252))
            .text_align(TextAlign::Center),
    );

    tree.begin_frame(root_style, None);
    for (i, lbl) in labels.iter().enumerate() {
        let st = if i % 2 == 0 {
            style_even.clone()
        } else {
            style_odd.clone()
        };
        tree.add_part(
            None,
            PartSpec::new(NodeId(i as u64 + 1))
                .layout(cell_layout.clone())
                .text(Cow::Owned(lbl.clone()))
                .style(st),
        );
    }
    tree.compute_layout(viewport);

    let mut scene = Scene::new();
    let mut tracker = DamageTracker::new();
    let mut engine = TextEngine::new();
    let mut renderer = Renderer::new(backend);

    // Warmup frame
    {
        scene.clear_commands();
        let mut cx = PaintCx::new(viewport, &mut scene);
        cx.clear(15, 23, 42);
        cx.push_clip(Rect {
            x: 0.0,
            y: 0.0,
            width: VP_W,
            height: VP_H,
        });
        tree.paint(&mut cx, None);
        cx.pop_clip();
    }
    let _ = renderer.render_damaged(&scene, &mut tracker, &mut engine);

    let target_idx = (count / 2).min(40);
    let target_id = NodeId(target_idx as u64 + 1);
    let target_base = if target_idx.is_multiple_of(2) {
        style_even
    } else {
        style_odd
    };
    let mut last_area = 0u64;
    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let t0 = Instant::now();
        tree.update_part_style(
            target_id,
            if step % 2 == 0 {
                style_hover.clone()
            } else {
                target_base.clone()
            },
        );
        scene.clear_commands();
        {
            let mut cx = PaintCx::new(viewport, &mut scene);
            cx.clear(15, 23, 42);
            cx.push_clip(Rect {
                x: 0.0,
                y: 0.0,
                width: VP_W,
                height: VP_H,
            });
            tree.paint(&mut cx, None);
            cx.pop_clip();
        }
        last_area = renderer.render_damaged(&scene, &mut tracker, &mut engine);
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    (out, last_area)
}

/// B6 using official `VirtualList` primitive (`VariableHeightVirtualizer` Fenwick Tree O(log N)).
pub fn bench_uicraft_b6_varlist_10k_virt(backend: UiCraftBackend, samples: usize) -> Vec<f64> {
    let count = 10_000usize;
    let labels: Vec<String> = (0..count)
        .map(|i| format!("Tin nhắn #{i:05} — Chiều cao biến thiên"))
        .collect();
    let heights: Vec<f64> = (0..count)
        .map(|i| match i % 3 {
            0 => 32.0,
            1 => 56.0,
            _ => 88.0,
        })
        .collect();
    let viewport = Size {
        width: VP_W,
        height: VP_H,
    };
    let mut vlist = VirtualList::new(NodeId(1), heights, viewport).with_overscan(1);
    let mut visible = Vec::with_capacity(32);
    let mut scene = Scene::new();
    let mut engine = TextEngine::new();
    let mut renderer = Renderer::new(backend);
    let text_style = TextStyle::new(13.0, (226, 232, 240));

    let mut draw_at = |item_ix: usize| {
        let target_y = vlist.virtualizer().offset_of(item_ix);
        let _ = vlist.scroll_to_y(target_y);
        vlist.visible_items_into(&mut visible);

        scene.clear_commands();
        let mut cx = PaintCx::new(viewport, &mut scene);
        cx.clear(15, 23, 42);
        cx.push_clip(Rect {
            x: 0.0,
            y: 0.0,
            width: VP_W,
            height: VP_H,
        });
        for item in &visible {
            let r = Rect {
                x: 0.0,
                y: item.viewport_y,
                width: VP_W,
                height: item.height,
            };
            let bg = if item.index % 2 == 0 {
                Color::from_rgba8(30, 41, 59, 255)
            } else {
                Color::from_rgba8(24, 33, 47, 255)
            };
            cx.fill_rounded_rect(r, 0.0, bg);
            cx.stroke_rounded_rect(r, 0.0, 1.0, Color::from_rgba8(51, 65, 85, 255));
            cx.draw_text_left(
                Rect {
                    x: 12.0,
                    y: item.viewport_y + 6.0,
                    width: VP_W - 24.0,
                    height: item.height - 12.0,
                },
                &labels[item.index],
                text_style,
            );
        }
        cx.pop_clip();
        renderer.render_full(&scene, &mut engine);
    };

    draw_at(0);
    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let item_ix = (step * 37) % 9_800;
        let t0 = Instant::now();
        draw_at(item_ix);
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}
