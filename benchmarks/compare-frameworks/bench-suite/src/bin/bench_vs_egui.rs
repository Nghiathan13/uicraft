//! Phase 1.2 Isolated Benchmark Runner (`egui 0.37.0`).
//!
//! Dùng cùng `CountingAllocator`, thống kê `median / p95 / p99`, `VmHWM` Peak RSS và schema JSON
//! chuẩn với Phase 1.1 (`bench_vs_gpui.rs`) để đối chiếu trực tiếp 1-1 với `UICraft` và `GPUI`.

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;

use bench_egui::phase1_2 as egui_b;

struct CountingAllocator;

static ALLOC_COUNT: AtomicU64 = AtomicU64::new(0);
static ALLOC_BYTES: AtomicU64 = AtomicU64::new(0);

#[global_allocator]
static GLOBAL: CountingAllocator = CountingAllocator;

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        ALLOC_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        ALLOC_BYTES.fetch_add(layout.size() as u64, Ordering::Relaxed);
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        ALLOC_COUNT.fetch_add(1, Ordering::Relaxed);
        ALLOC_BYTES.fetch_add(new_size as u64, Ordering::Relaxed);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

fn alloc_snapshot() -> (u64, u64) {
    (
        ALLOC_COUNT.load(Ordering::Relaxed),
        ALLOC_BYTES.load(Ordering::Relaxed),
    )
}

fn read_vm_hwm_mb() -> f64 {
    let Ok(status) = std::fs::read_to_string("/proc/self/status") else {
        return 0.0;
    };
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:")
            && let Some(kb_str) = rest.split_whitespace().next()
            && let Ok(kb) = kb_str.parse::<u64>()
        {
            return kb as f64 / 1024.0;
        }
    }
    0.0
}

#[derive(Debug, Serialize)]
struct BenchRecord {
    framework: String,
    scenario: String,
    scope_tag: String,
    samples: usize,
    median_us: f64,
    p95_us: f64,
    p99_us: f64,
    mean_us: f64,
    allocs_per_iter: f64,
    bytes_per_iter: f64,
    peak_rss_mb: f64,
    extra: serde_json::Value,
}

fn summarize(
    framework: &str,
    scenario: &str,
    scope_tag: &str,
    mut times_us: Vec<f64>,
    allocs_delta: u64,
    bytes_delta: u64,
    extra: serde_json::Value,
) -> BenchRecord {
    let n = times_us.len().max(1);
    times_us.sort_by(|a, b| a.total_cmp(b));
    let pct = |p: f64| -> f64 {
        let idx = ((p * (n.saturating_sub(1)) as f64).round() as usize).min(n - 1);
        times_us[idx]
    };
    let mean = times_us.iter().sum::<f64>() / n as f64;
    BenchRecord {
        framework: framework.to_string(),
        scenario: scenario.to_string(),
        scope_tag: scope_tag.to_string(),
        samples: n,
        median_us: pct(0.50),
        p95_us: pct(0.95),
        p99_us: pct(0.99),
        mean_us: mean,
        allocs_per_iter: allocs_delta as f64 / n as f64,
        bytes_per_iter: bytes_delta as f64 / n as f64,
        peak_rss_mb: read_vm_hwm_mb(),
        extra,
    }
}

fn emit(rec: &BenchRecord) {
    println!("{}", serde_json::to_string(rec).unwrap());
}

fn run_timed<F: FnOnce() -> Vec<f64>>(f: F) -> (Vec<f64>, u64, u64) {
    let (a0, b0) = alloc_snapshot();
    let times = f();
    let (a1, b1) = alloc_snapshot();
    (times, a1.saturating_sub(a0), b1.saturating_sub(b0))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: bench_vs_egui <scenario> [samples]");
        std::process::exit(2);
    }
    let scenario = args[1].as_str();
    let samples: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(60);

    match scenario {
        "b2_input_100" => {
            let (t, a, b) = run_timed(|| egui_b::bench_egui_b2_input_100(samples));
            emit(&summarize(
                "egui",
                "b2_input_100",
                "IMMEDIATE-RUN-UI",
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }
        "b2_shortcut_100" => {
            let (t, a, b) = run_timed(|| egui_b::bench_egui_b2_shortcut_100(samples));
            emit(&summarize(
                "egui",
                "b2_shortcut_100",
                "IMMEDIATE-RUN-UI",
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }
        "b3_full_500" => {
            let (t, a, b) = run_timed(|| egui_b::bench_egui_b3_dashboard_full(500, samples));
            emit(&summarize(
                "egui",
                "b3_full_500",
                "LAYOUT+TESSELLATE-ONLY",
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }
        "b3_full_2000" => {
            let (t, a, b) = run_timed(|| egui_b::bench_egui_b3_dashboard_full(2000, samples));
            emit(&summarize(
                "egui",
                "b3_full_2000",
                "LAYOUT+TESSELLATE-ONLY",
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }
        s @ ("b4_partial_500" | "b4_partial_2000" | "b4_partial_5000") => {
            let count = match s {
                "b4_partial_500" => 500,
                "b4_partial_2000" => 2000,
                _ => 5000,
            };
            let (t, a, b) = run_timed(|| egui_b::bench_egui_b4_partial(count, samples));
            emit(&summarize(
                "egui",
                s,
                "LAYOUT+TESSELLATE-ONLY",
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }
        "b5_vtable_100k" => {
            let (t, a, b) = run_timed(|| egui_b::bench_egui_b5_vtable_100k_scroll(samples));
            emit(&summarize(
                "egui",
                "b5_vtable_100k",
                "LAYOUT+TESSELLATE-ONLY",
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }
        "b6_varlist_10k" => {
            let (t, a, b) = run_timed(|| egui_b::bench_egui_b6_varlist_10k(samples));
            emit(&summarize(
                "egui",
                "b6_varlist_10k",
                "LAYOUT+TESSELLATE-ONLY",
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }
        "b7_editor_100k" => {
            let (a0, b0) = alloc_snapshot();
            let res = egui_b::bench_egui_b7_editor_100k_painter(samples);
            let (a1, b1) = alloc_snapshot();
            let avg_a = (a1 - a0) / 3;
            let avg_b = (b1 - b0) / 3;
            emit(&summarize(
                "egui-painter",
                "b7_editor_typing",
                "LAYOUT+TESSELLATE-ONLY",
                res.typing_us,
                avg_a,
                avg_b,
                serde_json::json!({}),
            ));
            emit(&summarize(
                "egui-painter",
                "b7_editor_caret_blink",
                "LAYOUT+TESSELLATE-ONLY",
                res.caret_blink_us,
                avg_a,
                avg_b,
                serde_json::json!({}),
            ));
            emit(&summarize(
                "egui-painter",
                "b7_editor_scroll",
                "LAYOUT+TESSELLATE-ONLY",
                res.scroll_us,
                avg_a,
                avg_b,
                serde_json::json!({}),
            ));
        }
        "b7_textedit_1k" => {
            let (t, a, b) = run_timed(|| egui_b::bench_egui_b7_textedit_1k_probe(samples));
            emit(&summarize(
                "egui-textedit-1k",
                "b7_textedit_1k_typing",
                "LAYOUT+TESSELLATE-ONLY",
                t,
                a,
                b,
                serde_json::json!({ "lines": 1000 }),
            ));
        }
        s @ ("b8_a11y_100" | "b8_a11y_500") => {
            let count = if s == "b8_a11y_100" { 100 } else { 500 };
            let (a0, b0) = alloc_snapshot();
            let (t, nodes) = egui_b::bench_egui_b8_a11y(count, samples);
            let (a1, b1) = alloc_snapshot();
            emit(&summarize(
                "egui-a11y",
                s,
                "IMMEDIATE+ACCESSKIT",
                t,
                a1 - a0,
                b1 - b0,
                serde_json::json!({ "accesskit_nodes": nodes }),
            ));
        }
        "b9_springs_100" => {
            let (t, a, b) = run_timed(|| egui_b::bench_egui_b9_springs_100(samples));
            emit(&summarize(
                "egui",
                "b9_springs_100",
                "LAYOUT+TESSELLATE-ONLY",
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }
        "b9_churn_500" => {
            let (t, a, b) = run_timed(|| egui_b::bench_egui_b9_tree_churn_500(samples));
            emit(&summarize(
                "egui",
                "b9_churn_500",
                "LAYOUT+TESSELLATE-ONLY",
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }
        _ => {
            eprintln!("Unknown scenario: {scenario}");
            std::process::exit(2);
        }
    }
}
