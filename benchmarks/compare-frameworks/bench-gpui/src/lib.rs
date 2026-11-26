//! Heavy, fair benchmark workloads for `gpui-ce 0.3.0` (`1280×720`, 100k×8 table, 500 widgets).

pub mod phase1_1;

use gpui::{
    App, AvailableSpace, Context, Entity, FocusHandle, Focusable, InteractiveElement, IntoElement,
    KeyDownEvent, ParentElement, Pixels, Render, Styled, TestAppContext, Window, div, point, px,
    rgb, size, uniform_list,
};

const VP_W: f32 = 1280.0;
const VP_H: f32 = 720.0;

struct ListView {
    count: usize,
    selected: usize,
    focus_handle: FocusHandle,
}

impl Focusable for ListView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for ListView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.selected;
        div()
            .track_focus(&self.focus_handle)
            .size_full()
            .on_key_down(cx.listener(|this, ev: &KeyDownEvent, _window, cx| {
                if ev.keystroke.key == "down" {
                    this.selected = (this.selected + 1) % this.count;
                    cx.notify();
                }
            }))
            .child(format!("Selected: {selected}"))
    }
}

/// Virtualized Data Table: 100.000 rows × 8 text columns in 1280×720.
struct VirtualTable100kView {
    last_rows: std::rc::Rc<std::cell::Cell<usize>>,
}

impl Render for VirtualTable100kView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let last = self.last_rows.clone();
        let col_w = VP_W / 8.0;
        uniform_list("vtable-100k", 100_000, move |range, _window, _cx| {
            last.set(range.len());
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
                                .child(format!("R{row_idx}·C{col}"))
                        }))
                })
                .collect()
        })
        .w(px(VP_W))
        .h(px(VP_H))
    }
}

/// Heavy Dashboard: 500 rounded bordered widgets with Vietnamese text labels in 1280×720.
struct Dashboard500View;

impl Render for Dashboard500View {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_wrap()
            .w(px(VP_W))
            .h(px(VP_H))
            .p(px(8.0))
            .bg(rgb(0x0f172a))
            .children((0..500).map(|i| {
                let bg = if i % 2 == 0 {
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
                    .child(format!("Nút #{i:03}"))
            }))
    }
}

pub fn run_gpui_smoke() -> (usize, usize) {
    let mut app_cx = TestAppContext::single();
    let last = std::rc::Rc::new(std::cell::Cell::new(0usize));
    let last_c = last.clone();
    let (vtable, cx) =
        app_cx.add_window_view(move |_, _| VirtualTable100kView { last_rows: last_c });
    let space = size(
        AvailableSpace::Definite(px(VP_W)),
        AvailableSpace::Definite(px(VP_H)),
    );
    cx.draw(point(px(0.0), px(0.0)), space, |_, _| {
        vtable.clone().into_any_element()
    });
    let visible_rows = last.get();

    let mut app_cx2 = TestAppContext::single();
    let (dash, cx2) = app_cx2.add_window_view(|_, _| Dashboard500View);
    cx2.draw(point(px(0.0), px(0.0)), space, |_, _| {
        dash.clone().into_any_element()
    });
    (visible_rows, 500)
}

#[derive(Debug, Clone, Copy)]
pub enum GpuiSteadyMode {
    Event100,
    VirtualTable100kX8,
    Dashboard500,
}

pub fn bench_gpui_steady_frames(iters: u64, mode: GpuiSteadyMode) -> std::time::Duration {
    let mut app_cx = TestAppContext::single();
    let space = size(
        AvailableSpace::Definite(px(VP_W)),
        AvailableSpace::Definite(px(VP_H)),
    );
    let origin: gpui::Point<Pixels> = point(px(0.0), px(0.0));

    match mode {
        GpuiSteadyMode::Event100 => {
            let (view, cx): (Entity<ListView>, _) = app_cx.add_window_view(|window, cx| {
                let focus_handle = cx.focus_handle();
                window.focus(&focus_handle, cx);
                ListView {
                    count: 100,
                    selected: 0,
                    focus_handle,
                }
            });
            cx.simulate_keystrokes("down");

            let start = std::time::Instant::now();
            for _ in 0..iters {
                for _ in 0..100 {
                    cx.simulate_keystrokes("down");
                }
                let _ = std::hint::black_box(cx.read(|app| view.read(app).selected));
            }
            start.elapsed()
        }
        GpuiSteadyMode::VirtualTable100kX8 => {
            let last_rows = std::rc::Rc::new(std::cell::Cell::new(0usize));
            let (view, cx) = app_cx.add_window_view(move |_, _| VirtualTable100kView { last_rows });
            cx.draw(origin, space, |_, _| view.clone().into_any_element());

            let start = std::time::Instant::now();
            for _ in 0..iters {
                cx.draw(origin, space, |_, _| view.clone().into_any_element());
            }
            start.elapsed()
        }
        GpuiSteadyMode::Dashboard500 => {
            let (view, cx) = app_cx.add_window_view(|_, _| Dashboard500View);
            cx.draw(origin, space, |_, _| view.clone().into_any_element());

            let start = std::time::Instant::now();
            for _ in 0..iters {
                cx.draw(origin, space, |_, _| view.clone().into_any_element());
            }
            start.elapsed()
        }
    }
}

/// Kết quả đo đối đầu 100k-line CodeEditor trên `gpui-ce 0.3.0` (cùng 1280×720, cùng 100.000 dòng Rust).
#[derive(Debug, Clone, Copy)]
pub struct GpuiTextBenchResult {
    pub typing_us: f64,
    pub caret_blink_us: f64,
    pub scroll_us: f64,
}

struct GpuiCodeEditor100k {
    lines: Vec<String>,
    top_line: usize,
    caret_visible: bool,
}

impl Render for GpuiCodeEditor100k {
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
                            .child(format!("{}", line_idx + 1)),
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

use gpui::prelude::FluentBuilder;

/// Chạy 3 bài đo 100k-line Editor tương đương 1-1 trên `gpui-ce 0.3.0` (`TestAppContext` layout + paint).
pub fn run_gpui_100k_editor_bench(iters: usize) -> GpuiTextBenchResult {
    use std::fmt::Write;
    use std::time::Instant;

    let lines: Vec<String> = (0..100_000usize)
        .map(|i| {
            let mut s = String::with_capacity(64);
            let _ = write!(
                s,
                "pub fn item_{i:06}(val: u64) -> u64 {{ val + {i} }} // Dòng #{i}"
            );
            s
        })
        .collect();

    let mut app_cx = TestAppContext::single();
    let space = size(
        AvailableSpace::Definite(px(VP_W)),
        AvailableSpace::Definite(px(VP_H)),
    );
    let origin: gpui::Point<Pixels> = point(px(0.0), px(0.0));

    let (view, cx) = app_cx.add_window_view(move |_, _| GpuiCodeEditor100k {
        lines,
        top_line: 50_000,
        caret_visible: true,
    });

    // Warmup
    cx.draw(origin, space, |_, _| view.clone().into_any_element());

    // 1. Typing latency (sửa 1 ký tự ở dòng 50_010 + vẽ lại khung)
    let t_type = Instant::now();
    for i in 0..iters {
        cx.update(|_, app| {
            view.update(app, |ed, _| {
                if i % 2 == 0 {
                    ed.lines[50_010].push('a');
                } else {
                    ed.lines[50_010].pop();
                }
            });
        });
        cx.draw(origin, space, |_, _| view.clone().into_any_element());
    }
    let typing_us = t_type.elapsed().as_secs_f64() * 1e6 / iters as f64;

    // 2. Caret blink latency
    let t_blink = Instant::now();
    for i in 0..iters {
        cx.update(|_, app| {
            view.update(app, |ed, _| {
                ed.caret_visible = i % 2 == 0;
            });
        });
        cx.draw(origin, space, |_, _| view.clone().into_any_element());
    }
    let caret_blink_us = t_blink.elapsed().as_secs_f64() * 1e6 / iters as f64;

    // 3. Scroll 100k-line document
    let t_scroll = Instant::now();
    for i in 0..iters {
        cx.update(|_, app| {
            view.update(app, |ed, _| {
                ed.top_line = 10_000 + (i * 3) % 80_000;
            });
        });
        cx.draw(origin, space, |_, _| view.clone().into_any_element());
    }
    let scroll_us = t_scroll.elapsed().as_secs_f64() * 1e6 / iters as f64;

    GpuiTextBenchResult {
        typing_us,
        caret_blink_us,
        scroll_us,
    }
}
