//! Phase 1.3 — Authentic, Apples-to-Apples Benchmark Suite for `iced 0.14.0`.
//!
//! Chạy trên **CẢ 2 BACKEND THẬT** của `iced 0.14`:
//! - **`CpuHarness` (`iced_tiny_skia 0.14.1`)**: dùng đúng pipeline `iced_graphics::damage::diff`
//!   + `damage::group` + `renderer.draw(&mut pixmap, &mut clip_mask, &viewport, &damage, bg)` (`[FULL-CPU-PIXEL]`).
//! - **`GpuHarness` (`iced_wgpu 0.14.0`)**: dùng offscreen `wgpu::Texture` 1280×720 bền vững +
//!   `renderer.present(...)` + `device.poll(Wait)` (không bị phạt readback CPU, `[FULL-GPU-SYNC]`).

use std::time::Instant;

use iced_core::keyboard::{self, Key, Modifiers};
use iced_core::layout::Limits;
use iced_core::mouse;
use iced_core::renderer;
use iced_core::widget::text as core_text;
use iced_core::{
    Background, Border, Color, Element, Event, Font, Length, Padding, Pixels, Point, Rectangle,
    Size, Theme, clipboard,
};
use iced_graphics::{Viewport, damage};
use iced_runtime::user_interface::{self, UserInterface};
use iced_widget::canvas::{self, Canvas, Frame, Geometry};
use iced_widget::{button, column, container, lazy, row, scrollable, text, text_editor};

pub const VP_W: f32 = 1280.0;
pub const VP_H: f32 = 720.0;

const BG_COLOR: Color = Color::from_rgb(15.0 / 255.0, 23.0 / 255.0, 42.0 / 255.0);
const CARD_EVEN: Color = Color::from_rgb(30.0 / 255.0, 58.0 / 255.0, 138.0 / 255.0);
const CARD_ODD: Color = Color::from_rgb(30.0 / 255.0, 41.0 / 255.0, 59.0 / 255.0);
const CARD_HOVER: Color = Color::from_rgb(59.0 / 255.0, 130.0 / 255.0, 246.0 / 255.0);
const CARD_BORDER: Color = Color::from_rgb(71.0 / 255.0, 85.0 / 255.0, 105.0 / 255.0);
const TEXT_LIGHT: Color = Color::from_rgb(248.0 / 255.0, 250.0 / 255.0, 252.0 / 255.0);

pub trait IcedBackendHarness {
    type Renderer: iced_core::Renderer
        + iced_core::text::Renderer<Font = Font>
        + iced_graphics::geometry::Renderer;

    fn renderer_mut(&mut self) -> &mut Self::Renderer;
    fn present_frame(&mut self, use_damage: bool) -> u64;
}

/// Real CPU software rasterizer using `iced_tiny_skia` + `damage::diff` (`[FULL-CPU-PIXEL]`).
pub struct CpuHarness {
    renderer: iced_tiny_skia::Renderer,
    pixmap: tiny_skia::Pixmap,
    clip_mask: tiny_skia::Mask,
    viewport: Viewport,
    last_layers: Option<Vec<iced_tiny_skia::Layer>>,
}

impl CpuHarness {
    pub fn new() -> Self {
        let viewport = Viewport::with_physical_size(Size::new(VP_W as u32, VP_H as u32), 1.0);
        Self {
            renderer: iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(13.0)),
            pixmap: tiny_skia::Pixmap::new(VP_W as u32, VP_H as u32).expect("pixmap"),
            clip_mask: tiny_skia::Mask::new(VP_W as u32, VP_H as u32).expect("clip_mask"),
            viewport,
            last_layers: None,
        }
    }
}

impl Default for CpuHarness {
    fn default() -> Self {
        Self::new()
    }
}

impl IcedBackendHarness for CpuHarness {
    type Renderer = iced_tiny_skia::Renderer;

    fn renderer_mut(&mut self) -> &mut Self::Renderer {
        &mut self.renderer
    }

    fn present_frame(&mut self, use_damage: bool) -> u64 {
        let full_rect = Rectangle::with_size(self.viewport.logical_size());
        let damage_rects = if use_damage {
            if let Some(prev) = &self.last_layers {
                let raw = damage::diff(
                    prev,
                    self.renderer.layers(),
                    |layer| vec![layer.bounds],
                    iced_tiny_skia::Layer::damage,
                );
                if raw.is_empty() {
                    return 0;
                }
                damage::group(raw, full_rect)
            } else {
                vec![full_rect]
            }
        } else {
            vec![full_rect]
        };

        if use_damage {
            self.last_layers = Some(self.renderer.layers().to_vec());
        } else {
            self.last_layers = None;
        }

        let area: u64 = damage_rects
            .iter()
            .map(|r| (r.width.max(0.0) * r.height.max(0.0)) as u64)
            .sum();

        self.renderer.draw(
            &mut self.pixmap.as_mut(),
            &mut self.clip_mask,
            &self.viewport,
            &damage_rects,
            BG_COLOR,
        );
        area
    }
}

/// Real GPU Vulkan offscreen renderer using `iced_wgpu` (`[FULL-GPU-SYNC]`).
#[cfg(feature = "gpu")]
pub struct GpuHarness {
    renderer: iced_wgpu::Renderer,
    device: iced_wgpu::wgpu::Device,
    format: iced_wgpu::wgpu::TextureFormat,
    _texture: iced_wgpu::wgpu::Texture,
    view: iced_wgpu::wgpu::TextureView,
    viewport: Viewport,
}

#[cfg(feature = "gpu")]
impl GpuHarness {
    pub fn new() -> Self {
        use iced_wgpu::wgpu;
        let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
            backends: wgpu::Backends::from_env().unwrap_or(wgpu::Backends::PRIMARY),
            flags: wgpu::InstanceFlags::empty(),
            ..Default::default()
        });
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            force_fallback_adapter: false,
            compatible_surface: None,
        }))
        .expect("iced_wgpu adapter");
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("bench-iced-wgpu"),
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits {
                max_bind_groups: 2,
                ..wgpu::Limits::default()
            },
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            trace: wgpu::Trace::Off,
            experimental_features: wgpu::ExperimentalFeatures::disabled(),
        }))
        .expect("iced_wgpu device");

        let format = if iced_graphics::color::GAMMA_CORRECTION {
            wgpu::TextureFormat::Rgba8UnormSrgb
        } else {
            wgpu::TextureFormat::Rgba8Unorm
        };
        let engine = iced_wgpu::Engine::new(
            &adapter,
            device.clone(),
            queue,
            format,
            None, // 1x AA to match UICraft's SDF AA fairly (no MSAAx4 penalty!)
            iced_graphics::Shell::headless(),
        );
        let renderer = iced_wgpu::Renderer::new(engine, Font::DEFAULT, Pixels(13.0));
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("bench-iced-offscreen"),
            size: wgpu::Extent3d {
                width: VP_W as u32,
                height: VP_H as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let viewport = Viewport::with_physical_size(Size::new(VP_W as u32, VP_H as u32), 1.0);
        Self {
            renderer,
            device,
            format,
            _texture: texture,
            view,
            viewport,
        }
    }
}

#[cfg(feature = "gpu")]
impl Default for GpuHarness {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "gpu")]
impl IcedBackendHarness for GpuHarness {
    type Renderer = iced_wgpu::Renderer;

    fn renderer_mut(&mut self) -> &mut Self::Renderer {
        &mut self.renderer
    }

    fn present_frame(&mut self, _use_damage: bool) -> u64 {
        let sub = self
            .renderer
            .present(Some(BG_COLOR), self.format, &self.view, &self.viewport);
        let _ = self.device.poll(iced_wgpu::wgpu::PollType::Wait {
            submission_index: Some(sub),
            timeout: None,
        });
        (VP_W * VP_H) as u64
    }
}

fn draw_element<'a, M: 'a, H: IcedBackendHarness>(
    harness: &mut H,
    cache: user_interface::Cache,
    element: Element<'a, M, Theme, H::Renderer>,
    use_damage: bool,
) -> (user_interface::Cache, u64) {
    let bounds = Size::new(VP_W, VP_H);
    let theme = Theme::Dark;
    let style = renderer::Style {
        text_color: TEXT_LIGHT,
    };
    let mut ui = UserInterface::build(element, bounds, cache, harness.renderer_mut());
    ui.draw(
        harness.renderer_mut(),
        &theme,
        &style,
        mouse::Cursor::Unavailable,
    );
    let next_cache = ui.into_cache();
    let area = harness.present_frame(use_damage);
    (next_cache, area)
}

// ============================================================================
// B2: Input & Elm Message Dispatch (100 ArrowDown events via UserInterface::update)
// ============================================================================

#[derive(Debug, Clone, Copy)]
enum ListMsg {
    Next,
}

pub fn bench_iced_b2_input_100(samples: usize) -> Vec<f64> {
    let labels: Vec<String> = (0..100).map(|i| format!("Mục #{i}")).collect();
    let mut renderer = iced_tiny_skia::Renderer::new(Font::DEFAULT, Pixels(13.0));
    let bounds = Size::new(VP_W, VP_H);
    let mut cache = user_interface::Cache::new();
    let mut selected = 0usize;
    let mut clip = clipboard::Null;
    let mut messages: Vec<ListMsg> = Vec::new();

    let key_ev = Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Named(keyboard::key::Named::ArrowDown),
        modified_key: Key::Named(keyboard::key::Named::ArrowDown),
        physical_key: keyboard::key::Physical::Code(keyboard::key::Code::ArrowDown),
        location: keyboard::Location::Standard,
        modifiers: Modifiers::empty(),
        text: None,
        repeat: false,
    });

    let build_view = |sel: usize| -> Element<'_, ListMsg, Theme, iced_tiny_skia::Renderer> {
        let mut col = column![].spacing(2);
        let start = sel.saturating_sub(12);
        let end = (start + 28).min(100);
        for (i, lbl) in labels[start..end].iter().enumerate() {
            let idx = start + i;
            let bg = if idx == sel { CARD_HOVER } else { CARD_ODD };
            col = col.push(
                container(text(lbl.as_str()).size(13))
                    .width(Length::Fill)
                    .height(24)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(bg)),
                        text_color: Some(TEXT_LIGHT),
                        ..Default::default()
                    }),
            );
        }
        col.into()
    };

    // Warmup
    let ui = UserInterface::build(build_view(selected), bounds, cache, &mut renderer);
    cache = ui.into_cache();

    let mut out = Vec::with_capacity(samples);
    for _ in 0..samples {
        let t0 = Instant::now();
        for _ in 0..100 {
            let mut ui = UserInterface::build(build_view(selected), bounds, cache, &mut renderer);
            let _ = ui.update(
                std::slice::from_ref(&key_ev),
                mouse::Cursor::Unavailable,
                &mut renderer,
                &mut clip,
                &mut messages,
            );
            // Simulate keyboard subscription -> Elm Message -> update()
            messages.push(ListMsg::Next);
            for msg in messages.drain(..) {
                match msg {
                    ListMsg::Next => selected = (selected + 1) % 100,
                }
            }
            cache = ui.into_cache();
        }
        let _ = std::hint::black_box(selected);
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

// ============================================================================
// B3: Dashboard Full Redraw (500 & 2,000 widgets — 100% dynamic mutation)
// ============================================================================

fn card_style(fill: Color) -> container::Style {
    container::Style {
        background: Some(Background::Color(fill)),
        text_color: Some(TEXT_LIGHT),
        border: Border {
            color: CARD_BORDER,
            width: 1.5,
            radius: 8.0.into(),
        },
        ..Default::default()
    }
}

fn build_dashboard_view<'a, R>(
    labels: &'a [String],
    flip: usize,
    hovered: Option<usize>,
) -> Element<'a, (), Theme, R>
where
    R: iced_core::Renderer + iced_core::text::Renderer<Font = Font> + 'a,
{
    let items: Vec<Element<'a, (), Theme, R>> = labels
        .iter()
        .enumerate()
        .map(|(i, lbl)| {
            let fill = if hovered == Some(i) {
                CARD_HOVER
            } else if (i + flip).is_multiple_of(2) {
                CARD_EVEN
            } else {
                CARD_ODD
            };
            container(
                text(lbl.as_str())
                    .size(12.5)
                    .wrapping(core_text::Wrapping::None),
            )
            .width(118)
            .height(34)
            .padding(4)
            .center_x(118)
            .center_y(34)
            .style(move |_| card_style(fill))
            .into()
        })
        .collect();

    container(row(items).spacing(8).wrap())
        .width(VP_W)
        .height(VP_H)
        .padding(8)
        .into()
}

pub fn bench_iced_b3_dashboard_full<H: IcedBackendHarness>(
    harness: &mut H,
    count: usize,
    samples: usize,
) -> Vec<f64> {
    let labels_a: Vec<String> = (0..count).map(|i| format!("Nút #{i:04}")).collect();
    let labels_b: Vec<String> = (0..count).map(|i| format!("Mục #{i:04}")).collect();
    let mut cache = user_interface::Cache::new();

    // Warmup
    let (c, _) = draw_element(
        harness,
        cache,
        build_dashboard_view(&labels_a, 0, None),
        false,
    );
    cache = c;

    let mut out = Vec::with_capacity(samples);
    for step in 1..=samples {
        let labels = if step % 2 == 0 { &labels_a } else { &labels_b };
        let t0 = Instant::now();
        let (c, _) = draw_element(
            harness,
            cache,
            build_dashboard_view(labels, step % 2, None),
            false,
        );
        cache = c;
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

// ============================================================================
// B4: Partial Single-Widget Update (500 / 2,000 / 5,000 widgets)
//   Mode A: `iced-naive` (view thường + `damage::diff`!)
//   Mode B: `iced-lazy` (`iced_widget::lazy` theo từng nhóm 20 nút + `damage::diff`!)
// ============================================================================

pub fn bench_iced_b4_partial_naive<H: IcedBackendHarness>(
    harness: &mut H,
    count: usize,
    samples: usize,
) -> (Vec<f64>, u64) {
    let labels: Vec<String> = (0..count).map(|i| format!("Nút #{i:04}")).collect();
    let mut cache = user_interface::Cache::new();

    let (c, _) = draw_element(harness, cache, build_dashboard_view(&labels, 0, None), true);
    cache = c;

    let target = (count / 2).min(40);
    let mut last_area = 0u64;
    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let hovered = if step % 2 == 0 { Some(target) } else { None };
        let t0 = Instant::now();
        let (c, area) = draw_element(
            harness,
            cache,
            build_dashboard_view(&labels, 0, hovered),
            true,
        );
        cache = c;
        last_area = area;
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    (out, last_area)
}

pub fn bench_iced_b4_partial_lazy<H: IcedBackendHarness>(
    harness: &mut H,
    count: usize,
    samples: usize,
) -> (Vec<f64>, u64)
where
    H::Renderer: 'static,
{
    let labels: Vec<&'static str> = (0..count)
        .map(|i| -> &'static str { Box::leak(format!("Nút #{i:04}").into_boxed_str()) })
        .collect();
    let chunk_size = 20usize;
    let chunks: Vec<Vec<(usize, &'static str)>> = labels
        .iter()
        .enumerate()
        .map(|(i, &s)| (i, s))
        .collect::<Vec<_>>()
        .chunks(chunk_size)
        .map(|c| c.to_vec())
        .collect();
    let chunks: &'static [Vec<(usize, &'static str)>] = Box::leak(chunks.into_boxed_slice());

    let build_lazy_view = |hovered: Option<usize>| -> Element<'static, (), Theme, H::Renderer> {
        let row_elems: Vec<Element<'static, (), Theme, H::Renderer>> = chunks
            .iter()
            .enumerate()
            .map(|(chunk_idx, items)| {
                let start = chunk_idx * chunk_size;
                let end = start + items.len();
                let local_hover = hovered.filter(|&h| h >= start && h < end);
                lazy((chunk_idx, local_hover), move |&(_, lh)| {
                    let cards: Vec<Element<'static, (), Theme, H::Renderer>> = items
                        .iter()
                        .map(|&(i, lbl)| {
                            let fill = if lh == Some(i) {
                                CARD_HOVER
                            } else if i % 2 == 0 {
                                CARD_EVEN
                            } else {
                                CARD_ODD
                            };
                            container(text(lbl).size(12.5).wrapping(core_text::Wrapping::None))
                                .width(118)
                                .height(34)
                                .padding(4)
                                .center_x(118)
                                .center_y(34)
                                .style(move |_| card_style(fill))
                                .into()
                        })
                        .collect();
                    row(cards).spacing(8).wrap()
                })
                .into()
            })
            .collect();

        container(
            scrollable(column(row_elems).spacing(8))
                .width(VP_W)
                .height(VP_H),
        )
        .width(VP_W)
        .height(VP_H)
        .padding(8)
        .into()
    };

    let mut cache = user_interface::Cache::new();
    let (c, _) = draw_element(harness, cache, build_lazy_view(None), true);
    cache = c;

    let target = (count / 2).min(40);
    let mut last_area = 0u64;
    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let hovered = if step % 2 == 0 { Some(target) } else { None };
        let t0 = Instant::now();
        let (c, area) = draw_element(harness, cache, build_lazy_view(hovered), true);
        cache = c;
        last_area = area;
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    (out, last_area)
}

// ============================================================================
// B5: Virtualized Table 100,000 × 8 (Active Scroll via Windowed Rows)
// ============================================================================

pub fn bench_iced_b5_vtable_100k_scroll<H: IcedBackendHarness>(
    harness: &mut H,
    samples: usize,
) -> Vec<f64> {
    let col_w = VP_W / 8.0;
    let visible_rows = 25usize;
    let mut cache = user_interface::Cache::new();

    let build_table = |top_row: usize| -> Element<'_, (), Theme, H::Renderer> {
        let rows: Vec<Element<'_, (), Theme, H::Renderer>> = (top_row..(top_row + visible_rows))
            .map(|row_idx| {
                let bg = if row_idx % 2 == 0 {
                    CARD_ODD
                } else {
                    Color::from_rgb(24.0 / 255.0, 33.0 / 255.0, 47.0 / 255.0)
                };
                let cells: Vec<Element<'_, (), Theme, H::Renderer>> = (0..8)
                    .map(|col| {
                        container(
                            text(format!("R{row_idx}·C{col}"))
                                .size(13)
                                .wrapping(core_text::Wrapping::None),
                        )
                        .width(col_w)
                        .height(30)
                        .padding(Padding::from([6, 8]))
                        .into()
                    })
                    .collect();
                container(row(cells))
                    .width(VP_W)
                    .height(30)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(bg)),
                        text_color: Some(TEXT_LIGHT),
                        ..Default::default()
                    })
                    .into()
            })
            .collect();
        container(column(rows)).width(VP_W).height(VP_H).into()
    };

    let (c, _) = draw_element(harness, cache, build_table(0), false);
    cache = c;

    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let target_row = (step * 47) % 99_000;
        let t0 = Instant::now();
        let (c, _) = draw_element(harness, cache, build_table(target_row), false);
        cache = c;
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

// ============================================================================
// B6: Variable-Height List (10,000 items — Prefix-Sum O(log N) Windowing)
// ============================================================================

pub fn bench_iced_b6_varlist_10k<H: IcedBackendHarness>(
    harness: &mut H,
    samples: usize,
) -> Vec<f64> {
    let count = 10_000usize;
    let labels: Vec<String> = (0..count)
        .map(|i| format!("Tin nhắn #{i:05} — Chiều cao biến thiên"))
        .collect();
    let mut prefix = Vec::with_capacity(count + 1);
    prefix.push(0.0f32);
    let mut acc = 0.0f32;
    for i in 0..count {
        let h = match i % 3 {
            0 => 32.0,
            1 => 56.0,
            _ => 88.0,
        };
        acc += h;
        prefix.push(acc);
    }

    let mut cache = user_interface::Cache::new();
    let build_list = |item_ix: usize| -> Element<'_, (), Theme, H::Renderer> {
        let y0 = prefix[item_ix];
        let y1 = y0 + VP_H + 64.0;
        let start = prefix.partition_point(|&p| p <= y0).saturating_sub(1);
        let end = prefix.partition_point(|&p| p < y1).min(count);

        let rows: Vec<Element<'_, (), Theme, H::Renderer>> = (start..end)
            .map(|ix| {
                let h = prefix[ix + 1] - prefix[ix];
                let bg = if ix % 2 == 0 {
                    CARD_ODD
                } else {
                    Color::from_rgb(24.0 / 255.0, 33.0 / 255.0, 47.0 / 255.0)
                };
                container(
                    text(labels[ix].as_str())
                        .size(13)
                        .wrapping(core_text::Wrapping::None),
                )
                .width(VP_W)
                .height(h)
                .padding(Padding::from([6, 12]))
                .style(move |_| container::Style {
                    background: Some(Background::Color(bg)),
                    text_color: Some(TEXT_LIGHT),
                    border: Border {
                        color: Color::from_rgb(51.0 / 255.0, 65.0 / 255.0, 85.0 / 255.0),
                        width: 1.0,
                        radius: 0.0.into(),
                    },
                    ..Default::default()
                })
                .into()
            })
            .collect();
        container(column(rows)).width(VP_W).height(VP_H).into()
    };

    let (c, _) = draw_element(harness, cache, build_list(0), false);
    cache = c;

    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let item_ix = (step * 37) % 9_800;
        let t0 = Instant::now();
        let (c, _) = draw_element(harness, cache, build_list(item_ix), false);
        cache = c;
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

// ============================================================================
// B7: 100k-Line Code Editor (Custom Virtualized + `damage::diff` + `text_editor` 1k Probe)
// ============================================================================

#[derive(Debug, Clone)]
pub struct IcedEditorSamples {
    pub typing_us: Vec<f64>,
    pub caret_blink_us: Vec<f64>,
    pub scroll_us: Vec<f64>,
    pub caret_damage_area_px: u64,
}

pub fn bench_iced_b7_editor_100k<H: IcedBackendHarness>(
    harness: &mut H,
    samples: usize,
) -> IcedEditorSamples {
    use std::fmt::Write;
    let mut lines: Vec<String> = (0..100_000usize)
        .map(|i| {
            let mut s = String::with_capacity(64);
            let _ = write!(
                s,
                "pub fn item_{i:06}(val: u64) -> u64 {{ val + {i} }} // Dòng #{i}"
            );
            s
        })
        .collect();

    let gutter_bg = Color::from_rgb(17.0 / 255.0, 24.0 / 255.0, 39.0 / 255.0);
    let gutter_fg = Color::from_rgb(100.0 / 255.0, 116.0 / 255.0, 139.0 / 255.0);
    let caret_color = Color::from_rgb(56.0 / 255.0, 189.0 / 255.0, 248.0 / 255.0);

    fn build_editor<'a, R>(
        lines: &'a [String],
        top_line: usize,
        caret_on: bool,
        gutter_bg: Color,
        gutter_fg: Color,
        caret_color: Color,
    ) -> Element<'a, (), Theme, R>
    where
        R: iced_core::Renderer + iced_core::text::Renderer<Font = Font> + 'a,
    {
        let start = top_line.min(lines.len().saturating_sub(36));
        let end = (start + 36).min(lines.len());
        let active_line = start + 10;

        let rows: Vec<Element<'a, (), Theme, R>> = (start..end)
            .map(|line_idx| {
                let is_active = line_idx == active_line;
                let row_bg = if is_active { CARD_ODD } else { BG_COLOR };
                let mut r = row![
                    container(
                        text(format!("{}", line_idx + 1))
                            .font(Font::MONOSPACE)
                            .size(13)
                            .wrapping(core_text::Wrapping::None)
                    )
                    .width(64)
                    .height(20)
                    .padding(Padding::from([2, 8]))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(gutter_bg)),
                        text_color: Some(gutter_fg),
                        ..Default::default()
                    }),
                    container(
                        text(lines[line_idx].as_str())
                            .font(Font::MONOSPACE)
                            .size(13)
                            .wrapping(core_text::Wrapping::None)
                    )
                    .height(20)
                    .padding(Padding::from([2, 8])),
                ];
                if is_active {
                    let c_bg = if caret_on { caret_color } else { row_bg };
                    r = r.push(container(text("")).width(2).height(18).style(move |_| {
                        container::Style {
                            background: Some(Background::Color(c_bg)),
                            ..Default::default()
                        }
                    }));
                }
                container(r)
                    .width(VP_W)
                    .height(20)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(row_bg)),
                        text_color: Some(TEXT_LIGHT),
                        ..Default::default()
                    })
                    .into()
            })
            .collect();

        container(column(rows)).width(VP_W).height(VP_H).into()
    }

    let mut cache = user_interface::Cache::new();
    let (c, _) = draw_element(
        harness,
        cache,
        build_editor(&lines, 50_000, true, gutter_bg, gutter_fg, caret_color),
        true,
    );
    cache = c;

    let mut typing_us = Vec::with_capacity(samples);
    for i in 0..samples {
        let t0 = Instant::now();
        if i % 2 == 0 {
            lines[50_010].push('a');
        } else {
            lines[50_010].pop();
        }
        let (c, _) = draw_element(
            harness,
            cache,
            build_editor(&lines, 50_000, true, gutter_bg, gutter_fg, caret_color),
            true,
        );
        cache = c;
        typing_us.push(t0.elapsed().as_secs_f64() * 1e6);
    }

    let mut caret_damage_area_px = 0u64;
    let mut caret_blink_us = Vec::with_capacity(samples);
    for i in 0..samples {
        let t0 = Instant::now();
        let (c, area) = draw_element(
            harness,
            cache,
            build_editor(
                &lines,
                50_000,
                i % 2 == 0,
                gutter_bg,
                gutter_fg,
                caret_color,
            ),
            true,
        );
        cache = c;
        caret_damage_area_px = area;
        caret_blink_us.push(t0.elapsed().as_secs_f64() * 1e6);
    }

    let mut scroll_us = Vec::with_capacity(samples);
    for i in 0..samples {
        let top = 10_000 + (i * 3) % 80_000;
        let t0 = Instant::now();
        let (c, _) = draw_element(
            harness,
            cache,
            build_editor(&lines, top, true, gutter_bg, gutter_fg, caret_color),
            true,
        );
        cache = c;
        scroll_us.push(t0.elapsed().as_secs_f64() * 1e6);
    }

    IcedEditorSamples {
        typing_us,
        caret_blink_us,
        scroll_us,
        caret_damage_area_px,
    }
}

/// Probe widget có sẵn `iced::widget::text_editor` trên 1,000 dòng Rust (so với `egui::TextEdit` 1k & `UICraft::CodeEditor` 100k).
pub fn bench_iced_b7_text_editor_1k_probe<H: IcedBackendHarness>(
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
    let mut content = text_editor::Content::<H::Renderer>::with_text(&doc);
    let mut cache = user_interface::Cache::new();

    let (c, _) = draw_element::<(), H>(
        harness,
        cache,
        container(text_editor(&content).height(VP_H))
            .width(VP_W)
            .height(VP_H)
            .into(),
        true,
    );
    cache = c;

    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let t0 = Instant::now();
        if step % 2 == 0 {
            content.perform(text_editor::Action::Edit(text_editor::Edit::Insert('a')));
        } else {
            content.perform(text_editor::Action::Edit(text_editor::Edit::Backspace));
        }
        let (c, _) = draw_element::<(), H>(
            harness,
            cache,
            container(text_editor(&content).height(VP_H))
                .width(VP_W)
                .height(VP_H)
                .into(),
            true,
        );
        cache = c;
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

// ============================================================================
// B9: 100 Concurrent Springs (`iced::widget::canvas`) & 500-Node Tree Churn
// ============================================================================

struct SpringsCanvas<'a> {
    offsets: &'a [f32],
}

impl<'a, R> canvas::Program<(), Theme, R> for SpringsCanvas<'a>
where
    R: iced_graphics::geometry::Renderer,
{
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &R,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry<R>> {
        let mut frame = Frame::new(renderer, bounds.size());
        frame.fill_rectangle(Point::ORIGIN, bounds.size(), BG_COLOR);
        let fill = Color::from_rgb(37.0 / 255.0, 99.0 / 255.0, 235.0 / 255.0);
        for (i, &ox) in self.offsets.iter().enumerate() {
            let row = (i / 10) as f32;
            let col = (i % 10) as f32;
            frame.fill_rectangle(
                Point::new(col * 120.0 + ox, row * 68.0 + 12.0),
                Size::new(90.0, 44.0),
                fill,
            );
        }
        vec![frame.into_geometry()]
    }
}

pub fn bench_iced_b9_springs_100<H: IcedBackendHarness>(
    harness: &mut H,
    samples: usize,
) -> Vec<f64> {
    let mut offsets = vec![0.0f32; 100];
    let mut velocities = vec![0.0f32; 100];
    let mut cache = user_interface::Cache::new();

    let (c, _) = draw_element(
        harness,
        cache,
        Canvas::new(SpringsCanvas { offsets: &offsets })
            .width(VP_W)
            .height(VP_H)
            .into(),
        false,
    );
    cache = c;

    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let target = if (step / 30) % 2 == 0 {
            24.0f32
        } else {
            0.0f32
        };
        let t0 = Instant::now();
        let dt = 0.008f32;
        for i in 0..100 {
            let f = -300.0 * (offsets[i] - target) - 28.0 * velocities[i];
            velocities[i] += f * dt;
            offsets[i] += velocities[i] * dt;
        }
        let (c, _) = draw_element(
            harness,
            cache,
            Canvas::new(SpringsCanvas { offsets: &offsets })
                .width(VP_W)
                .height(VP_H)
                .into(),
            false,
        );
        cache = c;
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

pub fn bench_iced_b9_tree_churn_500<H: IcedBackendHarness>(
    harness: &mut H,
    samples: usize,
) -> Vec<f64> {
    let labels: Vec<String> = (0..500).map(|i| format!("Item #{i:03}")).collect();
    let mut cache = user_interface::Cache::new();

    let build_mode = |mode_a: bool| -> Element<'_, (), Theme, H::Renderer> {
        if mode_a {
            let items: Vec<Element<'_, (), Theme, H::Renderer>> = labels
                .iter()
                .map(|lbl| {
                    button(
                        text(lbl.as_str())
                            .size(12)
                            .wrapping(core_text::Wrapping::None),
                    )
                    .width(110)
                    .height(30)
                    .into()
                })
                .collect();
            container(row(items).spacing(4).wrap())
                .width(VP_W)
                .height(VP_H)
                .into()
        } else {
            let rows: Vec<Element<'_, (), Theme, H::Renderer>> = (0..25)
                .map(|r| {
                    let cols: Vec<Element<'_, (), Theme, H::Renderer>> = (0..20)
                        .map(|c| {
                            let idx = r * 20 + c;
                            button(
                                text(labels[idx].as_str())
                                    .size(11)
                                    .wrapping(core_text::Wrapping::None),
                            )
                            .width(62)
                            .height(26)
                            .into()
                        })
                        .collect();
                    row(cols).spacing(2).into()
                })
                .collect();
            container(column(rows).spacing(2))
                .width(VP_W)
                .height(VP_H)
                .into()
        }
    };

    let (c, _) = draw_element(harness, cache, build_mode(true), false);
    cache = c;

    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let t0 = Instant::now();
        let (c, _) = draw_element(harness, cache, build_mode(step % 2 == 0), false);
        cache = c;
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

/// Smoke frame for B1 cold-start TTFF + Peak RSS measurement.
pub fn run_iced_smoke<H: IcedBackendHarness>(harness: &mut H) -> u64 {
    let labels: Vec<String> = (0..500).map(|i| format!("Nút #{i:04}")).collect();
    let (_, area) = draw_element(
        harness,
        user_interface::Cache::new(),
        build_dashboard_view(&labels, 0, None),
        false,
    );
    let _ = Limits::new(Size::ZERO, Size::new(VP_W, VP_H));
    area
}
