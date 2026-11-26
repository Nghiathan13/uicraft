//! Phase 1.4 — Authentic, Apples-to-Apples Benchmark Suite for `Slint 1.19.1`.
//!
//! Chạy trên **CẢ 2 BACKEND THẬT** của `Slint 1.19.1`:
//! - **`CpuHarness` (`MinimalSoftwareWindow` + `SoftwareRenderer` + `RepaintBufferType::ReusedBuffer`)**:
//!   partial dirty-region rasterizer thật (`[FULL-CPU-PIXEL]`), trả về `PhysicalRegion` (`damage_area_px`).
//! - **`GpuHarness` (`FemtoVGWGPURenderer` trên `wgpu 30` — cùng `wgpu 30` với UICraft!)**:
//!   render trực tiếp vào offscreen `wgpu::Texture` 1280×720 + `device.poll(Wait)` (không readback CPU, `[FULL-GPU-SYNC]`).

#[cfg(feature = "gpu")]
use std::cell::Cell;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use slint::platform::software_renderer::{
    MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType,
};
use slint::platform::{Key, Platform, PlatformError, WindowAdapter, WindowEvent};
use slint::{
    Color, ComponentHandle, Model, ModelNotify, ModelRc, ModelTracker, PhysicalSize, SharedString,
    VecModel,
};

#[allow(clippy::all, dead_code, unused_imports)]
pub mod bench_ui {
    include!(concat!(env!("OUT_DIR"), "/bench_ui.rs"));
}

#[cfg(feature = "a11y-testing")]
#[allow(clippy::all, dead_code, unused_imports)]
pub mod a11y_ui {
    include!(concat!(env!("OUT_DIR"), "/a11y_ui.rs"));
}

use bench_ui::{
    B2ListWindow, B5TableWindow, B6VarListWindow, B7EditorWindow, B7TextEditProbeWindow,
    B9ChurnWindow, B9SpringsWindow, B34DashboardWindow, CardItem, EditorLineItem, SpringRect,
    TableRowItem, VarListItem,
};

pub const VP_W: u32 = 1280;
pub const VP_H: u32 = 720;

const CARD_EVEN: Color = Color::from_rgb_u8(30, 58, 138);
const CARD_ODD: Color = Color::from_rgb_u8(30, 41, 59);
const CARD_HOVER: Color = Color::from_rgb_u8(59, 130, 246);

// ============================================================================
// Backend Harnesses: CPU (SoftwareRenderer) & GPU (FemtoVGWGPURenderer wgpu-30)
// ============================================================================

pub trait SlintBackendHarness {
    /// Ensure a frame is rendered after property/model mutation and return `damage_area_px`.
    fn render_frame(&mut self) -> u64;
}

struct CpuPlatform {
    window: Rc<MinimalSoftwareWindow>,
}

impl Platform for CpuPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.window.clone())
    }
}

pub struct CpuHarness {
    pub window: Rc<MinimalSoftwareWindow>,
    buffer: Vec<PremultipliedRgbaColor>,
}

impl CpuHarness {
    pub fn init_platform() -> Self {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer);
        window.set_size(PhysicalSize::new(VP_W, VP_H));
        slint::platform::set_platform(Box::new(CpuPlatform {
            window: window.clone(),
        }))
        .expect("set Slint CPU platform");
        Self {
            window,
            buffer: vec![PremultipliedRgbaColor::default(); (VP_W * VP_H) as usize],
        }
    }
}

impl SlintBackendHarness for CpuHarness {
    fn render_frame(&mut self) -> u64 {
        slint::platform::update_timers_and_animations();
        let mut area = 0u64;
        self.window.draw_if_needed(|renderer| {
            let region = renderer.render(&mut self.buffer, VP_W as usize);
            area = region
                .iter()
                .map(|(_, sz)| sz.width as u64 * sz.height as u64)
                .sum();
        });
        let _ = std::hint::black_box(self.buffer.first().copied());
        area
    }
}

#[cfg(feature = "gpu")]
pub struct GpuHarness {
    window_adapter: Rc<WgpuWindowAdapter>,
    device: wgpu::Device,
    _texture: wgpu::Texture,
    texture_view: wgpu::TextureView,
    format: wgpu::TextureFormat,
}

#[cfg(feature = "gpu")]
struct WgpuWindowAdapter {
    window: slint::Window,
    renderer: i_slint_renderer_femtovg::FemtoVGWGPURenderer,
    needs_redraw: Cell<bool>,
    size: Cell<PhysicalSize>,
}

#[cfg(feature = "gpu")]
impl WgpuWindowAdapter {
    fn new(renderer: i_slint_renderer_femtovg::FemtoVGWGPURenderer) -> Rc<Self> {
        Rc::new_cyclic(|w: &std::rc::Weak<Self>| Self {
            window: slint::Window::new(w.clone()),
            renderer,
            needs_redraw: Cell::new(true),
            size: Cell::new(PhysicalSize::new(VP_W, VP_H)),
        })
    }
}

#[cfg(feature = "gpu")]
impl WindowAdapter for WgpuWindowAdapter {
    fn window(&self) -> &slint::Window {
        &self.window
    }

    fn renderer(&self) -> &dyn slint::platform::Renderer {
        &self.renderer
    }

    fn size(&self) -> PhysicalSize {
        self.size.get()
    }

    fn set_size(&self, size: slint::WindowSize) {
        let sf = self.window.scale_factor();
        self.size.set(size.to_physical(sf));
        self.window.dispatch_event(WindowEvent::Resized {
            size: size.to_logical(sf),
        });
    }

    fn request_redraw(&self) {
        self.needs_redraw.set(true);
    }
}

#[cfg(feature = "gpu")]
struct GpuPlatform {
    adapter: Rc<WgpuWindowAdapter>,
}

#[cfg(feature = "gpu")]
impl Platform for GpuPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.adapter.clone())
    }
}

#[cfg(feature = "gpu")]
impl GpuHarness {
    pub fn init_platform() -> Self {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::VULKAN,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .expect("Vulkan adapter available (check VK_DRIVER_FILES)");
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("bench-slint-gpu"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
            memory_hints: wgpu::MemoryHints::Performance,
            trace: wgpu::Trace::Off,
        }))
        .expect("create wgpu device");

        let renderer = i_slint_renderer_femtovg::FemtoVGWGPURenderer::new(
            instance,
            device.clone(),
            queue.clone(),
        )
        .expect("create FemtoVGWGPURenderer");

        let window_adapter = WgpuWindowAdapter::new(renderer);
        window_adapter
            .window()
            .set_size(PhysicalSize::new(VP_W, VP_H));

        slint::platform::set_platform(Box::new(GpuPlatform {
            adapter: window_adapter.clone(),
        }))
        .expect("set Slint GPU platform");

        let format = wgpu::TextureFormat::Rgba8Unorm;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("bench-slint-offscreen"),
            size: wgpu::Extent3d {
                width: VP_W,
                height: VP_H,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let texture_view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        Self {
            window_adapter,
            device,
            _texture: texture,
            texture_view,
            format,
        }
    }
}

#[cfg(feature = "gpu")]
impl SlintBackendHarness for GpuHarness {
    fn render_frame(&mut self) -> u64 {
        slint::platform::update_timers_and_animations();
        self.window_adapter.needs_redraw.set(false);
        self.window_adapter
            .renderer
            .render_to_texture_view(&self.texture_view, VP_W, VP_H, self.format)
            .expect("FemtoVGWGPURenderer render_to_texture_view");
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        (VP_W as u64) * (VP_H as u64)
    }
}

// ============================================================================
// B2: Input Dispatch (100x ArrowDown on 100-item List)
// ============================================================================

pub fn bench_slint_b2_input_100(harness: &mut CpuHarness, samples: usize) -> Vec<f64> {
    let app = B2ListWindow::new().expect("B2ListWindow");
    let labels: Vec<SharedString> = (0..28)
        .map(|i| SharedString::from(format!("Mục #{i}")))
        .collect();
    app.set_visible_labels(ModelRc::new(VecModel::from(labels)));
    app.show().unwrap();
    app.invoke_focus_list();
    let _ = harness.render_frame();

    let down: SharedString = Key::DownArrow.into();
    let mut out = Vec::with_capacity(samples);
    for _ in 0..samples {
        let t0 = Instant::now();
        for _ in 0..100 {
            harness
                .window
                .dispatch_event(WindowEvent::KeyPressed { text: down.clone() });
            harness
                .window
                .dispatch_event(WindowEvent::KeyReleased { text: down.clone() });
        }
        let _ = std::hint::black_box(app.get_selected());
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

// ============================================================================
// B3: Dashboard Full Redraw (500 & 2,000 widgets — 100% dynamic mutation)
// ============================================================================

pub fn bench_slint_b3_dashboard_full<H: SlintBackendHarness>(
    harness: &mut H,
    count: usize,
    samples: usize,
) -> Vec<f64> {
    let app = B34DashboardWindow::new().expect("B34DashboardWindow");
    let labels_a: Vec<SharedString> = (0..count)
        .map(|i| SharedString::from(format!("Nút #{i:04}")))
        .collect();
    let labels_b: Vec<SharedString> = (0..count)
        .map(|i| SharedString::from(format!("Mục #{i:04}")))
        .collect();

    let init_cards: Vec<CardItem> = (0..count)
        .map(|i| CardItem {
            label: labels_a[i].clone(),
            fill: if i.is_multiple_of(2) {
                CARD_EVEN
            } else {
                CARD_ODD
            },
        })
        .collect();
    let model = Rc::new(VecModel::from(init_cards));
    app.set_cards(ModelRc::from(model.clone()));
    app.show().unwrap();
    let _ = harness.render_frame();

    let mut out = Vec::with_capacity(samples);
    for step in 1..=samples {
        let flip = step % 2;
        let labels = if flip == 0 { &labels_a } else { &labels_b };
        let t0 = Instant::now();
        for (i, lbl) in labels.iter().enumerate() {
            let fill = if (i + flip).is_multiple_of(2) {
                CARD_EVEN
            } else {
                CARD_ODD
            };
            model.set_row_data(
                i,
                CardItem {
                    label: lbl.clone(),
                    fill,
                },
            );
        }
        let _ = harness.render_frame();
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

// ============================================================================
// B4: Partial Single-Widget Update (500 / 2,000 / 5,000 — Slint Home-Turf!)
// ============================================================================

pub fn bench_slint_b4_partial<H: SlintBackendHarness>(
    harness: &mut H,
    count: usize,
    samples: usize,
) -> (Vec<f64>, u64) {
    let app = B34DashboardWindow::new().expect("B34DashboardWindow");
    let init_cards: Vec<CardItem> = (0..count)
        .map(|i| CardItem {
            label: SharedString::from(format!("Nút #{i:04}")),
            fill: if i.is_multiple_of(2) {
                CARD_EVEN
            } else {
                CARD_ODD
            },
        })
        .collect();
    let model = Rc::new(VecModel::from(init_cards));
    app.set_cards(ModelRc::from(model.clone()));
    app.show().unwrap();
    let _ = harness.render_frame();

    let target = (count / 2).min(40);
    let target_label = SharedString::from(format!("Nút #{target:04}"));
    let base_fill = if target.is_multiple_of(2) {
        CARD_EVEN
    } else {
        CARD_ODD
    };

    let mut last_area = 0u64;
    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let fill = if step % 2 == 0 { CARD_HOVER } else { base_fill };
        let t0 = Instant::now();
        model.set_row_data(
            target,
            CardItem {
                label: target_label.clone(),
                fill,
            },
        );
        last_area = harness.render_frame();
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    (out, last_area)
}

// ============================================================================
// B5: Virtualized Table 100,000 x 8 via Zero-Copy Model + Built-in ListView
// ============================================================================

struct Virtual100kTableModel {
    tracker: ModelNotify,
}

impl Model for Virtual100kTableModel {
    type Data = TableRowItem;

    fn row_count(&self) -> usize {
        100_000
    }

    fn row_data(&self, row: usize) -> Option<Self::Data> {
        if row >= 100_000 {
            return None;
        }
        Some(TableRowItem {
            even: row.is_multiple_of(2),
            c0: SharedString::from(format!("R{row}·C0")),
            c1: SharedString::from(format!("R{row}·C1")),
            c2: SharedString::from(format!("R{row}·C2")),
            c3: SharedString::from(format!("R{row}·C3")),
            c4: SharedString::from(format!("R{row}·C4")),
            c5: SharedString::from(format!("R{row}·C5")),
            c6: SharedString::from(format!("R{row}·C6")),
            c7: SharedString::from(format!("R{row}·C7")),
        })
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        &self.tracker
    }
}

pub fn bench_slint_b5_vtable_100k<H: SlintBackendHarness>(
    harness: &mut H,
    samples: usize,
) -> Vec<f64> {
    let app = B5TableWindow::new().expect("B5TableWindow");
    app.set_rows(ModelRc::new(Virtual100kTableModel {
        tracker: ModelNotify::default(),
    }));
    app.show().unwrap();
    let _ = harness.render_frame();

    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let top_row = (step * 17) % 99_900;
        let t0 = Instant::now();
        app.set_scroll_y(-(top_row as f32 * 28.0));
        let _ = harness.render_frame();
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

// ============================================================================
// B6: Variable-Height List 10,000 via Zero-Copy Model + Built-in ListView
// ============================================================================

struct Virtual10kVarListModel {
    tracker: ModelNotify,
}

impl Model for Virtual10kVarListModel {
    type Data = VarListItem;

    fn row_count(&self) -> usize {
        10_000
    }

    fn row_data(&self, row: usize) -> Option<Self::Data> {
        if row >= 10_000 {
            return None;
        }
        let h = (32 + (row % 5) * 16) as f32;
        Some(VarListItem {
            h,
            even: row.is_multiple_of(2),
            title: SharedString::from(format!("Hạng mục #{row:05} ({}px)", h as u32)),
            subtitle: if h >= 64.0 {
                SharedString::from("Chi tiết phụ cho mục chiều cao biến thiên")
            } else {
                SharedString::default()
            },
        })
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        &self.tracker
    }
}

pub fn bench_slint_b6_varlist_10k<H: SlintBackendHarness>(
    harness: &mut H,
    samples: usize,
) -> Vec<f64> {
    let app = B6VarListWindow::new().expect("B6VarListWindow");
    app.set_items(ModelRc::new(Virtual10kVarListModel {
        tracker: ModelNotify::default(),
    }));
    app.show().unwrap();
    let _ = harness.render_frame();

    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let scroll_px = ((step * 113) % 500_000) as f32;
        let t0 = Instant::now();
        app.set_scroll_y(-scroll_px);
        let _ = harness.render_frame();
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

// ============================================================================
// B7: 100,000-Line Code Editor Viewport + Built-in TextEdit 1k-Line Probe
// ============================================================================

pub struct SlintEditorSamples {
    pub typing_us: Vec<f64>,
    pub caret_blink_us: Vec<f64>,
    pub scroll_us: Vec<f64>,
    pub caret_damage_area_px: u64,
}

pub fn bench_slint_b7_editor_100k<H: SlintBackendHarness>(
    harness: &mut H,
    samples: usize,
) -> SlintEditorSamples {
    let mut lines: Vec<String> = (0..100_000usize)
        .map(|i| format!("pub fn item_{i:06}(val: u64) -> u64 {{ val + {i} }} // Dòng #{i}"))
        .collect();

    let app = B7EditorWindow::new().expect("B7EditorWindow");
    let visible: Vec<EditorLineItem> = (50_000..50_036)
        .enumerate()
        .map(|(offset, idx)| EditorLineItem {
            line_no: SharedString::from(format!("{}", idx + 1)),
            code: SharedString::from(lines[idx].as_str()),
            active: offset == 10,
        })
        .collect();
    let model = Rc::new(VecModel::from(visible));
    app.set_lines(ModelRc::from(model.clone()));
    app.set_caret_on(true);
    app.show().unwrap();
    let _ = harness.render_frame();

    // 1. Typing 1 char on active line (O(1) single row update!)
    let mut typing_us = Vec::with_capacity(samples);
    for i in 0..samples {
        let t0 = Instant::now();
        if i % 2 == 0 {
            lines[50_010].push('a');
        } else {
            lines[50_010].pop();
        }
        model.set_row_data(
            10,
            EditorLineItem {
                line_no: SharedString::from("50011"),
                code: SharedString::from(lines[50_010].as_str()),
                active: true,
            },
        );
        let _ = harness.render_frame();
        typing_us.push(t0.elapsed().as_secs_f64() * 1e6);
    }

    // 2. Caret blink (O(1) single bool property toggle!)
    let mut caret_damage_area_px = 0u64;
    let mut caret_blink_us = Vec::with_capacity(samples);
    for i in 0..samples {
        let t0 = Instant::now();
        app.set_caret_on(i % 2 == 0);
        caret_damage_area_px = harness.render_frame();
        caret_blink_us.push(t0.elapsed().as_secs_f64() * 1e6);
    }

    // 3. Scroll to cold lines
    let mut scroll_us = Vec::with_capacity(samples);
    for i in 0..samples {
        let top = 10_000 + (i * 3) % 80_000;
        let t0 = Instant::now();
        for offset in 0..36 {
            let idx = top + offset;
            model.set_row_data(
                offset,
                EditorLineItem {
                    line_no: SharedString::from(format!("{}", idx + 1)),
                    code: SharedString::from(lines[idx].as_str()),
                    active: offset == 10,
                },
            );
        }
        let _ = harness.render_frame();
        scroll_us.push(t0.elapsed().as_secs_f64() * 1e6);
    }

    SlintEditorSamples {
        typing_us,
        caret_blink_us,
        scroll_us,
        caret_damage_area_px,
    }
}

pub fn bench_slint_b7_text_edit_1k_probe<H: SlintBackendHarness>(
    harness: &mut H,
    samples: usize,
) -> Vec<f64> {
    use std::fmt::Write;
    let mut doc = String::with_capacity(1_000 * 64);
    for i in 0..1_000usize {
        let _ = writeln!(
            doc,
            "pub fn item_{i:06}(val: u64) -> u64 {{ val + {i} }} // Dòng #{i}"
        );
    }

    let app = B7TextEditProbeWindow::new().expect("B7TextEditProbeWindow");
    app.set_doc_text(SharedString::from(doc.as_str()));
    app.show().unwrap();
    let _ = harness.render_frame();

    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let t0 = Instant::now();
        if step % 2 == 0 {
            doc.push('a');
        } else {
            doc.pop();
        }
        app.set_doc_text(SharedString::from(doc.as_str()));
        let _ = harness.render_frame();
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

// ============================================================================
// B8: Accessibility Tree Traversal via `i-slint-backend-testing` ElementHandle
// ============================================================================

#[cfg(feature = "a11y-testing")]
pub fn bench_slint_b8_a11y(count: usize, samples: usize) -> (Vec<f64>, usize) {
    use a11y_ui::{A11yItem, B8A11yWindow};
    use i_slint_backend_testing::ElementQuery;

    i_slint_backend_testing::init_no_event_loop();
    let app = B8A11yWindow::new().expect("B8A11yWindow");
    let items: Vec<A11yItem> = (0..count)
        .map(|i| A11yItem {
            role_kind: (i % 3) as i32,
            label: SharedString::from(format!("Điều khiển #{i:03}")),
            val: SharedString::from(format!("{}", i % 100)),
            checked: i % 2 == 0,
        })
        .collect();
    app.set_items(ModelRc::new(VecModel::from(items)));
    app.show().unwrap();

    let mut node_count = 0usize;
    let mut out = Vec::with_capacity(samples);
    for _ in 0..samples {
        let t0 = Instant::now();
        let elements = ElementQuery::from_root(&app).match_descendants().find_all();
        let mut accessible = 0usize;
        for el in &elements {
            if let Some(role) = el.accessible_role() {
                let _ = std::hint::black_box((
                    role,
                    el.accessible_label(),
                    el.accessible_value(),
                    el.accessible_checked(),
                ));
                accessible += 1;
            }
        }
        node_count = accessible;
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    (out, node_count)
}

// ============================================================================
// B9: 100 Concurrent Springs & 500-Node Structural Tree Churn
// ============================================================================

pub fn bench_slint_b9_springs_100<H: SlintBackendHarness>(
    harness: &mut H,
    samples: usize,
) -> Vec<f64> {
    let app = B9SpringsWindow::new().expect("B9SpringsWindow");
    let fills: Vec<Color> = (0..100)
        .map(|i| Color::from_rgb_u8(50 + ((i * 2) % 180) as u8, 130, 240))
        .collect();
    let init: Vec<SpringRect> = (0..100)
        .map(|i| SpringRect {
            rx: ((i % 10) as f32) * 120.0 + 16.0,
            ry: ((i / 10) as f32) * 68.0 + 16.0,
            fill: fills[i],
        })
        .collect();
    let model = Rc::new(VecModel::from(init));
    app.set_springs(ModelRc::from(model.clone()));
    app.show().unwrap();
    let _ = harness.render_frame();

    let mut pos = [0.0f32; 100];
    let mut vel = [0.0f32; 100];
    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let target = if (step / 30).is_multiple_of(2) {
            80.0f32
        } else {
            0.0
        };
        let t0 = Instant::now();
        for i in 0..100 {
            let force = (target - pos[i]) * 180.0 - vel[i] * 18.0;
            vel[i] += force * (1.0 / 60.0);
            pos[i] += vel[i] * (1.0 / 60.0);
            model.set_row_data(
                i,
                SpringRect {
                    rx: ((i % 10) as f32) * 120.0 + 16.0 + pos[i],
                    ry: ((i / 10) as f32) * 68.0 + 16.0,
                    fill: fills[i],
                },
            );
        }
        let _ = harness.render_frame();
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

pub fn bench_slint_b9_tree_churn_500<H: SlintBackendHarness>(
    harness: &mut H,
    samples: usize,
) -> Vec<f64> {
    let app = B9ChurnWindow::new().expect("B9ChurnWindow");
    let labels: Vec<SharedString> = (0..500)
        .map(|i| SharedString::from(format!("Item #{i:03}")))
        .collect();
    app.set_labels(ModelRc::new(VecModel::from(labels)));
    app.set_mode_a(true);
    app.show().unwrap();
    let _ = harness.render_frame();

    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let t0 = Instant::now();
        app.set_mode_a(step % 2 == 0);
        let _ = harness.render_frame();
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

/// Smoke frame for B1 cold-start TTFF + Peak RSS measurement.
pub fn run_slint_smoke<H: SlintBackendHarness>(harness: &mut H) -> u64 {
    let app = B34DashboardWindow::new().expect("B34DashboardWindow");
    let cards: Vec<CardItem> = (0..500usize)
        .map(|i| CardItem {
            label: SharedString::from(format!("Nút #{i:04}")),
            fill: if i.is_multiple_of(2) {
                CARD_EVEN
            } else {
                CARD_ODD
            },
        })
        .collect();
    app.set_cards(ModelRc::new(VecModel::from(cards)));
    app.show().unwrap();
    let _ = RefCell::new(());
    harness.render_frame()
}
