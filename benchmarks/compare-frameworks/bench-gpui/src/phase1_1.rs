//! Phase 1.1 — Idiomatic, Best-Practice Benchmark Suite for `gpui-ce 0.3.0`.
//!
//! Mục tiêu: cho GPUI chạy ở **đúng phong độ tối ưu nhất** theo hướng dẫn hiệu năng chính thức của GPUI
//! (`SharedString`, `Entity::cached(StyleRefinement)` Retained View Replay, `canvas()+shape_line()`
//! kiểu Zed, `list()` chiều cao động, `uniform_list()` + `UniformListScrollHandle`, và `AccessKit`
//! thật qua `window.set_a11y_forced(true)`).

use std::sync::Arc;
use std::time::Instant;

use gpui::prelude::*;
use gpui::{
    AnyElement, App, Bounds, Context, Entity, FocusHandle, Focusable, Font, FontWeight, KeyBinding,
    KeyDownEvent, ListAlignment, ListOffset, ListState, PaintQuad, ScrollStrategy, SharedString,
    StyleRefinement, TestApp, TextAlign, TextRun, UniformListScrollHandle, Window, WindowBounds,
    WindowOptions, accesskit, actions, canvas, div, hsla, list, point, px, rgb, size, uniform_list,
};

const VP_W: f32 = 1280.0;
const VP_H: f32 = 720.0;

actions!(bench_gpui_phase1, [BenchChordAction]);

fn window_opts_1280x720() -> WindowOptions {
    let bounds = Bounds::new(point(px(0.0), px(0.0)), size(px(VP_W), px(VP_H)));
    WindowOptions::new().window_bounds(Some(WindowBounds::Windowed(bounds)))
}

// ============================================================================
// B2: Input Dispatch (100 ArrowDown) + Hierarchical Action/KeyBinding Dispatch
// ============================================================================

struct KeyAndActionView {
    count: usize,
    selected: usize,
    action_hits: usize,
    focus_handle: FocusHandle,
}

impl Focusable for KeyAndActionView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for KeyAndActionView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .key_context("BenchEditor")
            .track_focus(&self.focus_handle)
            .size_full()
            .on_action(cx.listener(|this, _: &BenchChordAction, _window, cx| {
                this.action_hits += 1;
                cx.notify();
            }))
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _window, cx| {
                if ev.keystroke.key == "down" {
                    this.selected = (this.selected + 1) % this.count;
                    cx.notify();
                }
            }))
            .child(SharedString::from(format!(
                "Sel:{} Act:{}",
                self.selected, self.action_hits
            )))
    }
}

pub fn bench_gpui_b2_input_100(samples: usize) -> Vec<f64> {
    let mut app = TestApp::new();
    app.update(|cx| {
        cx.bind_keys([KeyBinding::new(
            "g d",
            BenchChordAction,
            Some("BenchEditor"),
        )]);
    });
    let mut win = app.open_window_with_options(window_opts_1280x720(), |window, cx| {
        let fh = cx.focus_handle();
        window.focus(&fh, cx);
        KeyAndActionView {
            count: 100,
            selected: 0,
            action_hits: 0,
            focus_handle: fh,
        }
    });
    win.draw();

    // Warmup
    win.simulate_keystrokes("down");

    let mut out = Vec::with_capacity(samples);
    for _ in 0..samples {
        let t0 = Instant::now();
        for _ in 0..100 {
            win.simulate_keystrokes("down");
        }
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    let _ = std::hint::black_box(win.read(|v, _| v.selected));
    out
}

pub fn bench_gpui_b2_action_chord_100(samples: usize) -> Vec<f64> {
    let mut app = TestApp::new();
    app.update(|cx| {
        cx.bind_keys([KeyBinding::new(
            "g d",
            BenchChordAction,
            Some("BenchEditor"),
        )]);
    });
    let mut win = app.open_window_with_options(window_opts_1280x720(), |window, cx| {
        let fh = cx.focus_handle();
        window.focus(&fh, cx);
        KeyAndActionView {
            count: 100,
            selected: 0,
            action_hits: 0,
            focus_handle: fh,
        }
    });
    win.draw();
    win.simulate_keystrokes("g d");

    let mut out = Vec::with_capacity(samples);
    for _ in 0..samples {
        let t0 = Instant::now();
        for _ in 0..100 {
            win.simulate_keystrokes("g d");
        }
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    let _ = std::hint::black_box(win.read(|v, _| v.action_hits));
    out
}

// ============================================================================
// B3: Dashboard Full Redraw (500 & 2,000 widgets — 100% dynamic mutation, SharedString)
// ============================================================================

struct DynamicDashboardView {
    labels_a: Arc<Vec<SharedString>>,
    labels_b: Arc<Vec<SharedString>>,
    frame: usize,
}

impl Render for DynamicDashboardView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let labels = if self.frame % 2 == 0 {
            &self.labels_a
        } else {
            &self.labels_b
        };
        let flip = self.frame % 2;
        div()
            .flex()
            .flex_wrap()
            .w(px(VP_W))
            .h(px(VP_H))
            .p(px(8.0))
            .bg(rgb(0x0f172a))
            .children(labels.iter().enumerate().map(|(i, lbl)| {
                let bg = if (i + flip) % 2 == 0 {
                    rgb(0x1e3a8a)
                } else {
                    rgb(0x1e293b)
                };
                div()
                    .w(px(118.0))
                    .h(px(34.0))
                    .m(px(4.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(rgb(0x475569))
                    .bg(bg)
                    .child(lbl.clone())
            }))
    }
}

pub fn bench_gpui_b3_dashboard_full(count: usize, samples: usize) -> Vec<f64> {
    let labels_a: Arc<Vec<SharedString>> = Arc::new(
        (0..count)
            .map(|i| SharedString::from(format!("Nút #{i:04}")))
            .collect(),
    );
    let labels_b: Arc<Vec<SharedString>> = Arc::new(
        (0..count)
            .map(|i| SharedString::from(format!("Mục #{i:04}")))
            .collect(),
    );
    let mut app = TestApp::new();
    let mut win =
        app.open_window_with_options(window_opts_1280x720(), |_, _| DynamicDashboardView {
            labels_a,
            labels_b,
            frame: 0,
        });
    win.draw();

    let mut out = Vec::with_capacity(samples);
    for step in 1..=samples {
        let t0 = Instant::now();
        win.update(|view, _, cx| {
            view.frame = step;
            cx.notify();
        });
        win.draw();
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

// ============================================================================
// B4: Partial Single-Widget Update (500 / 2,000 / 5,000 widgets)
//   Mode A: Monolithic uncached view (baseline)
//   Mode B: Idiomatic Retained `Entity::cached(StyleRefinement)` (GPUI's TRUE superpower!)
// ============================================================================

struct NaivePartialView {
    labels: Arc<Vec<SharedString>>,
    hovered: Option<usize>,
}

impl Render for NaivePartialView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let hovered = self.hovered;
        div()
            .flex()
            .flex_wrap()
            .w(px(VP_W))
            .h(px(VP_H))
            .p(px(8.0))
            .bg(rgb(0x0f172a))
            .children(self.labels.iter().enumerate().map(|(i, lbl)| {
                let bg = if hovered == Some(i) {
                    rgb(0x3b82f6)
                } else if i % 2 == 0 {
                    rgb(0x1e3a8a)
                } else {
                    rgb(0x1e293b)
                };
                div()
                    .w(px(118.0))
                    .h(px(34.0))
                    .m(px(4.0))
                    .rounded(px(8.0))
                    .border_1()
                    .border_color(rgb(0x475569))
                    .bg(bg)
                    .child(lbl.clone())
            }))
    }
}

pub fn bench_gpui_b4_partial_naive(count: usize, samples: usize) -> Vec<f64> {
    let labels: Arc<Vec<SharedString>> = Arc::new(
        (0..count)
            .map(|i| SharedString::from(format!("Nút #{i:04}")))
            .collect(),
    );
    let mut app = TestApp::new();
    let mut win = app.open_window_with_options(window_opts_1280x720(), |_, _| NaivePartialView {
        labels,
        hovered: None,
    });
    win.draw();

    let target = (count / 2).min(40);
    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let next = if step % 2 == 0 { Some(target) } else { None };
        let t0 = Instant::now();
        win.update(|view, _, cx| {
            view.hovered = next;
            cx.notify();
        });
        win.draw();
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

struct CachedCardView {
    index: usize,
    label: SharedString,
    hovered: bool,
}

impl Render for CachedCardView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let bg = if self.hovered {
            rgb(0x3b82f6)
        } else if self.index % 2 == 0 {
            rgb(0x1e3a8a)
        } else {
            rgb(0x1e293b)
        };
        div()
            .size_full()
            .rounded(px(8.0))
            .border_1()
            .border_color(rgb(0x475569))
            .bg(bg)
            .child(self.label.clone())
    }
}

struct RetainedDashboardView {
    cards: Vec<Entity<CachedCardView>>,
}

impl Render for RetainedDashboardView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let card_style = StyleRefinement::default()
            .w(px(118.0))
            .h(px(34.0))
            .m(px(4.0));
        div()
            .flex()
            .flex_wrap()
            .w(px(VP_W))
            .h(px(VP_H))
            .p(px(8.0))
            .bg(rgb(0x0f172a))
            .children(
                self.cards
                    .iter()
                    .map(|card| card.clone().cached(card_style.clone())),
            )
    }
}

pub fn bench_gpui_b4_partial_retained(count: usize, samples: usize) -> Vec<f64> {
    let mut app = TestApp::new();
    let mut target_card: Option<Entity<CachedCardView>> = None;
    let target_idx = (count / 2).min(40);
    let mut win = app.open_window_with_options(window_opts_1280x720(), |_, cx| {
        let cards: Vec<Entity<CachedCardView>> = (0..count)
            .map(|i| {
                let ent = cx.new(|_| CachedCardView {
                    index: i,
                    label: SharedString::from(format!("Nút #{i:04}")),
                    hovered: false,
                });
                if i == target_idx {
                    target_card = Some(ent.clone());
                }
                ent
            })
            .collect();
        RetainedDashboardView { cards }
    });
    win.draw();

    let target_card = target_card.expect("target card");
    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let next = step % 2 == 0;
        let t0 = Instant::now();
        app.update(|cx| {
            target_card.update(cx, |card, cx| {
                card.hovered = next;
                cx.notify();
            });
        });
        win.draw();
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

// ============================================================================
// B5: Virtualized Table 100,000 × 8 with Active Scrolling (`uniform_list`)
// ============================================================================

struct VirtualTableScrollView {
    scroll_handle: UniformListScrollHandle,
    total_rows: usize,
}

impl Render for VirtualTableScrollView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let col_w = VP_W / 8.0;
        uniform_list("vtable-100k-scroll", self.total_rows, move |range, _, _| {
            range
                .map(|row_idx| {
                    let bg = if row_idx % 2 == 0 {
                        rgb(0x1e293b)
                    } else {
                        rgb(0x18212f)
                    };
                    div()
                        .flex()
                        .flex_row()
                        .h(px(30.0))
                        .w(px(VP_W))
                        .bg(bg)
                        .children((0..8).map(move |col| {
                            div()
                                .w(px(col_w))
                                .h(px(30.0))
                                .px(px(8.0))
                                .child(SharedString::from(format!("R{row_idx}·C{col}")))
                        }))
                })
                .collect()
        })
        .track_scroll(&self.scroll_handle)
        .w(px(VP_W))
        .h(px(VP_H))
    }
}

pub fn bench_gpui_b5_vtable_100k_scroll(samples: usize) -> Vec<f64> {
    let mut app = TestApp::new();
    let scroll_handle = UniformListScrollHandle::new();
    let handle_c = scroll_handle.clone();
    let mut win =
        app.open_window_with_options(window_opts_1280x720(), move |_, _| VirtualTableScrollView {
            scroll_handle: handle_c,
            total_rows: 100_000,
        });
    win.draw();

    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let target_row = (step * 47) % 99_000;
        let t0 = Instant::now();
        scroll_handle.scroll_to_item(target_row, ScrollStrategy::Top);
        win.update(|_, _, cx| cx.notify());
        win.draw();
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

// ============================================================================
// B6: Variable-Height Virtualized List (10,000 items — GPUI `list()` home turf!)
// ============================================================================

struct VarHeightListView {
    state: ListState,
    labels: Arc<Vec<SharedString>>,
}

impl Render for VarHeightListView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let labels = self.labels.clone();
        list(self.state.clone(), move |ix, _window, _cx| -> AnyElement {
            let h = match ix % 3 {
                0 => 32.0,
                1 => 56.0,
                _ => 88.0,
            };
            let bg = if ix % 2 == 0 {
                rgb(0x1e293b)
            } else {
                rgb(0x18212f)
            };
            div()
                .w(px(VP_W))
                .h(px(h))
                .px(px(12.0))
                .bg(bg)
                .border_b_1()
                .border_color(rgb(0x334155))
                .child(labels[ix].clone())
                .into_any_element()
        })
        .w(px(VP_W))
        .h(px(VP_H))
    }
}

pub fn bench_gpui_b6_varlist_10k(samples: usize) -> Vec<f64> {
    let count = 10_000usize;
    let labels: Arc<Vec<SharedString>> = Arc::new(
        (0..count)
            .map(|i| SharedString::from(format!("Tin nhắn #{i:05} — Chiều cao biến thiên")))
            .collect(),
    );
    let state = ListState::new(count, ListAlignment::Top, px(64.0));
    let state_c = state.clone();
    let mut app = TestApp::new();
    let mut win =
        app.open_window_with_options(window_opts_1280x720(), move |_, _| VarHeightListView {
            state: state_c,
            labels,
        });
    win.draw();

    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let item_ix = (step * 37) % 9_800;
        let t0 = Instant::now();
        state.scroll_to(ListOffset {
            item_ix,
            offset_in_item: px(0.0),
        });
        win.update(|_, _, cx| cx.notify());
        win.draw();
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

// ============================================================================
// B7: 100k-Line Code Editor — BOTH `div()` AND Zed-Idiomatic `canvas() + shape_line()`!
// ============================================================================

#[derive(Debug, Clone)]
pub struct GpuiEditorSamples {
    pub typing_us: Vec<f64>,
    pub caret_blink_us: Vec<f64>,
    pub scroll_us: Vec<f64>,
}

fn generate_100k_shared_lines() -> Vec<SharedString> {
    use std::fmt::Write;
    (0..100_000usize)
        .map(|i| {
            let mut s = String::with_capacity(64);
            let _ = write!(
                s,
                "pub fn item_{i:06}(val: u64) -> u64 {{ val + {i} }} // Dòng #{i}"
            );
            SharedString::from(s)
        })
        .collect()
}

struct GpuiZedCanvasEditor {
    lines: Vec<SharedString>,
    top_line: usize,
    caret_visible: bool,
}

impl Render for GpuiZedCanvasEditor {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let start = self.top_line.min(self.lines.len().saturating_sub(36));
        let end = (start + 36).min(self.lines.len());
        let visible: Vec<(usize, SharedString)> = (start..end)
            .map(|idx| (idx, self.lines[idx].clone()))
            .collect();
        let caret_on = self.caret_visible;
        let active_line = start + 10;

        canvas(
            move |bounds, window, _cx| {
                let font = Font {
                    family: SharedString::from(".SystemUIFont"),
                    weight: FontWeight::NORMAL,
                    ..Default::default()
                };
                let font_size = px(13.0);
                let text_color = hsla(0.6, 0.2, 0.96, 1.0);
                let gutter_color = hsla(0.6, 0.15, 0.55, 1.0);
                let ts = window.text_system();
                let shaped: Vec<_> = visible
                    .into_iter()
                    .map(|(line_idx, text)| {
                        let gutter_text = SharedString::from(format!("{}", line_idx + 1));
                        let g_run = TextRun {
                            len: gutter_text.len(),
                            font: font.clone(),
                            color: gutter_color,
                            background_color: None,
                            underline: None,
                            strikethrough: None,
                            letter_spacing: None,
                        };
                        let c_run = TextRun {
                            len: text.len(),
                            font: font.clone(),
                            color: text_color,
                            background_color: None,
                            underline: None,
                            strikethrough: None,
                            letter_spacing: None,
                        };
                        let g_shaped = ts.shape_line(gutter_text, font_size, &[g_run]);
                        let c_shaped = ts.shape_line(text, font_size, &[c_run]);
                        (line_idx, g_shaped, c_shaped)
                    })
                    .collect();
                (bounds, shaped)
            },
            move |_bounds, (bounds, shaped), window, cx| {
                // Background + gutter
                window.paint_quad(PaintQuad::new(bounds).background(rgb(0x0f172a)));
                let gutter_bounds = Bounds::new(bounds.origin, size(px(64.0), bounds.size.height));
                window.paint_quad(PaintQuad::new(gutter_bounds).background(rgb(0x111827)));

                let line_h = px(20.0);
                for (row, (line_idx, g_shaped, c_shaped)) in shaped.iter().enumerate() {
                    let y = bounds.origin.y + px(row as f32 * 20.0);
                    if *line_idx == active_line {
                        let row_bounds =
                            Bounds::new(point(bounds.origin.x, y), size(bounds.size.width, line_h));
                        window.paint_quad(PaintQuad::new(row_bounds).background(rgb(0x1e293b)));
                    }
                    let _ = g_shaped.paint(
                        point(bounds.origin.x + px(8.0), y),
                        line_h,
                        TextAlign::Left,
                        None,
                        window,
                        cx,
                    );
                    let _ = c_shaped.paint(
                        point(bounds.origin.x + px(72.0), y),
                        line_h,
                        TextAlign::Left,
                        None,
                        window,
                        cx,
                    );
                    if *line_idx == active_line && caret_on {
                        let caret_bounds = Bounds::new(
                            point(bounds.origin.x + px(160.0), y + px(1.0)),
                            size(px(2.0), px(18.0)),
                        );
                        window.paint_quad(PaintQuad::new(caret_bounds).background(rgb(0x38bdf8)));
                    }
                }
            },
        )
        .w(px(VP_W))
        .h(px(VP_H))
    }
}

pub fn bench_gpui_b7_editor_100k_canvas(samples: usize) -> GpuiEditorSamples {
    let lines = generate_100k_shared_lines();
    let base_line = lines[50_010].to_string();
    let edited_line = SharedString::from(format!("{base_line}a"));
    let orig_line = lines[50_010].clone();

    let mut app = TestApp::new();
    let mut win =
        app.open_window_with_options(window_opts_1280x720(), |_, _| GpuiZedCanvasEditor {
            lines,
            top_line: 50_000,
            caret_visible: true,
        });
    win.draw();

    let mut typing_us = Vec::with_capacity(samples);
    for i in 0..samples {
        let next_str = if i % 2 == 0 {
            edited_line.clone()
        } else {
            orig_line.clone()
        };
        let t0 = Instant::now();
        win.update(|ed, _, cx| {
            ed.lines[50_010] = next_str;
            cx.notify();
        });
        win.draw();
        typing_us.push(t0.elapsed().as_secs_f64() * 1e6);
    }

    let mut caret_blink_us = Vec::with_capacity(samples);
    for i in 0..samples {
        let t0 = Instant::now();
        win.update(|ed, _, cx| {
            ed.caret_visible = i % 2 == 0;
            cx.notify();
        });
        win.draw();
        caret_blink_us.push(t0.elapsed().as_secs_f64() * 1e6);
    }

    let mut scroll_us = Vec::with_capacity(samples);
    for i in 0..samples {
        let t0 = Instant::now();
        win.update(|ed, _, cx| {
            ed.top_line = 10_000 + (i * 3) % 80_000;
            cx.notify();
        });
        win.draw();
        scroll_us.push(t0.elapsed().as_secs_f64() * 1e6);
    }

    GpuiEditorSamples {
        typing_us,
        caret_blink_us,
        scroll_us,
    }
}

struct GpuiDivEditor {
    lines: Vec<SharedString>,
    top_line: usize,
    caret_visible: bool,
}

impl Render for GpuiDivEditor {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let start = self.top_line.min(self.lines.len().saturating_sub(36));
        let end = (start + 36).min(self.lines.len());
        let caret_on = self.caret_visible;
        let active_line = start + 10;

        div()
            .flex()
            .flex_col()
            .w(px(VP_W))
            .h(px(VP_H))
            .bg(rgb(0x0f172a))
            .children((start..end).map(|line_idx| {
                let is_active = line_idx == active_line;
                let row_bg = if is_active {
                    rgb(0x1e293b)
                } else {
                    rgb(0x0f172a)
                };
                div()
                    .flex()
                    .flex_row()
                    .h(px(20.0))
                    .w(px(VP_W))
                    .bg(row_bg)
                    .child(
                        div()
                            .w(px(64.0))
                            .h(px(20.0))
                            .bg(rgb(0x111827))
                            .child(SharedString::from(format!("{}", line_idx + 1))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .h(px(20.0))
                            .child(self.lines[line_idx].clone())
                            .when(is_active && caret_on, |d| {
                                d.child(div().w(px(2.0)).h(px(18.0)).bg(rgb(0x38bdf8)))
                            }),
                    )
            }))
    }
}

pub fn bench_gpui_b7_editor_100k_div(samples: usize) -> GpuiEditorSamples {
    let lines = generate_100k_shared_lines();
    let base_line = lines[50_010].to_string();
    let edited_line = SharedString::from(format!("{base_line}a"));
    let orig_line = lines[50_010].clone();

    let mut app = TestApp::new();
    let mut win = app.open_window_with_options(window_opts_1280x720(), |_, _| GpuiDivEditor {
        lines,
        top_line: 50_000,
        caret_visible: true,
    });
    win.draw();

    let mut typing_us = Vec::with_capacity(samples);
    for i in 0..samples {
        let next_str = if i % 2 == 0 {
            edited_line.clone()
        } else {
            orig_line.clone()
        };
        let t0 = Instant::now();
        win.update(|ed, _, cx| {
            ed.lines[50_010] = next_str;
            cx.notify();
        });
        win.draw();
        typing_us.push(t0.elapsed().as_secs_f64() * 1e6);
    }

    let mut caret_blink_us = Vec::with_capacity(samples);
    for i in 0..samples {
        let t0 = Instant::now();
        win.update(|ed, _, cx| {
            ed.caret_visible = i % 2 == 0;
            cx.notify();
        });
        win.draw();
        caret_blink_us.push(t0.elapsed().as_secs_f64() * 1e6);
    }

    let mut scroll_us = Vec::with_capacity(samples);
    for i in 0..samples {
        let t0 = Instant::now();
        win.update(|ed, _, cx| {
            ed.top_line = 10_000 + (i * 3) % 80_000;
            cx.notify();
        });
        win.draw();
        scroll_us.push(t0.elapsed().as_secs_f64() * 1e6);
    }

    GpuiEditorSamples {
        typing_us,
        caret_blink_us,
        scroll_us,
    }
}

// ============================================================================
// B8: Real AccessKit A11y Tree Generation (100 & 500 controls)
// ============================================================================

struct A11yWidgetsView {
    labels: Arc<Vec<SharedString>>,
    tick: usize,
}

impl Render for A11yWidgetsView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let tick = self.tick;
        div()
            .id("a11y-root")
            .role(accesskit::Role::Group)
            .aria_label("Dashboard Controls")
            .flex()
            .flex_wrap()
            .w(px(VP_W))
            .h(px(VP_H))
            .children(self.labels.iter().enumerate().map(|(i, lbl)| {
                match i % 3 {
                    0 => div()
                        .id(i)
                        .role(accesskit::Role::Button)
                        .aria_label(lbl.clone())
                        .w(px(100.0))
                        .h(px(28.0)),
                    1 => div()
                        .id(i)
                        .role(accesskit::Role::CheckBox)
                        .aria_label(lbl.clone())
                        .aria_toggled(accesskit::Toggled::from((i + tick) % 2 == 0))
                        .w(px(100.0))
                        .h(px(28.0)),
                    _ => div()
                        .id(i)
                        .role(accesskit::Role::Slider)
                        .aria_label(lbl.clone())
                        .aria_numeric_value(((i + tick) % 100) as f64)
                        .aria_min_numeric_value(0.0)
                        .aria_max_numeric_value(100.0)
                        .w(px(100.0))
                        .h(px(28.0)),
                }
            }))
    }
}

pub fn bench_gpui_b8_a11y(count: usize, samples: usize) -> (Vec<f64>, usize) {
    let labels: Arc<Vec<SharedString>> = Arc::new(
        (0..count)
            .map(|i| SharedString::from(format!("Control #{i:03}")))
            .collect(),
    );
    let mut app = TestApp::new();
    let mut win = app.open_window_with_options(window_opts_1280x720(), |window, _| {
        window.set_a11y_forced(true);
        A11yWidgetsView { labels, tick: 0 }
    });
    win.draw();

    let mut node_count = 0usize;
    let mut out = Vec::with_capacity(samples);
    for step in 1..=samples {
        let t0 = Instant::now();
        win.update(|view, _, cx| {
            view.tick = step;
            cx.notify();
        });
        win.draw();
        node_count = win.update(|_, window, _| window.a11y_tree().map_or(0, |t| t.nodes.len()));
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    (out, node_count)
}

// ============================================================================
// B9: 120 FPS Animation (100 concurrent springs) + Tree Churn (500 nodes)
// ============================================================================

struct Springs100View {
    offsets: Vec<f32>,
}

impl Render for Springs100View {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .w(px(VP_W))
            .h(px(VP_H))
            .bg(rgb(0x0f172a))
            .children(self.offsets.iter().enumerate().map(|(i, &ox)| {
                let row = (i / 10) as f32;
                let col = (i % 10) as f32;
                div()
                    .absolute()
                    .left(px(col * 120.0 + ox))
                    .top(px(row * 68.0 + 12.0))
                    .w(px(90.0))
                    .h(px(44.0))
                    .rounded(px(8.0))
                    .bg(rgb(0x2563eb))
            }))
    }
}

pub fn bench_gpui_b9_springs_100(samples: usize) -> Vec<f64> {
    let mut app = TestApp::new();
    let mut win = app.open_window_with_options(window_opts_1280x720(), |_, _| Springs100View {
        offsets: vec![0.0; 100],
    });
    win.draw();

    let mut velocities = vec![0.0f32; 100];
    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let target = if (step / 30) % 2 == 0 {
            24.0f32
        } else {
            0.0f32
        };
        let t0 = Instant::now();
        win.update(|view, _, cx| {
            let dt = 0.008f32;
            for i in 0..100 {
                let f = -300.0 * (view.offsets[i] - target) - 28.0 * velocities[i];
                velocities[i] += f * dt;
                view.offsets[i] += velocities[i] * dt;
            }
            cx.notify();
        });
        win.draw();
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

struct TreeChurn500View {
    labels: Arc<Vec<SharedString>>,
    mode_a: bool,
}

impl Render for TreeChurn500View {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        if self.mode_a {
            div()
                .flex()
                .flex_wrap()
                .w(px(VP_W))
                .h(px(VP_H))
                .children((0..500).map(|i| {
                    div()
                        .w(px(110.0))
                        .h(px(30.0))
                        .m(px(2.0))
                        .rounded(px(6.0))
                        .bg(rgb(0x1e3a8a))
                        .child(self.labels[i].clone())
                }))
                .into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .w(px(VP_W))
                .h(px(VP_H))
                .children((0..25).map(|row| {
                    div()
                        .flex()
                        .flex_row()
                        .w(px(VP_W))
                        .h(px(28.0))
                        .children((0..20).map(|col| {
                            let idx = row * 20 + col;
                            div()
                                .w(px(62.0))
                                .h(px(26.0))
                                .rounded(px(4.0))
                                .bg(rgb(0x1e293b))
                                .child(self.labels[idx].clone())
                        }))
                }))
                .into_any_element()
        }
    }
}

pub fn bench_gpui_b9_tree_churn_500(samples: usize) -> Vec<f64> {
    let labels: Arc<Vec<SharedString>> = Arc::new(
        (0..500)
            .map(|i| SharedString::from(format!("Item #{i:03}")))
            .collect(),
    );
    let mut app = TestApp::new();
    let mut win = app.open_window_with_options(window_opts_1280x720(), |_, _| TreeChurn500View {
        labels,
        mode_a: true,
    });
    win.draw();

    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let t0 = Instant::now();
        win.update(|view, _, cx| {
            view.mode_a = step % 2 == 0;
            cx.notify();
        });
        win.draw();
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}
