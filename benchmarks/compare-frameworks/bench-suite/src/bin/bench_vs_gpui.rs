//! Phase 1.1 Isolated Benchmark Runner (`UICraft` vs `gpui-ce 0.3.0`).
//!
//! Chạy MỘT kịch bản + MỘT target trên mỗi tiến trình độc lập để đo chính xác:
//! - `median_us`, `p95_us`, `p99_us`, `mean_us`
//! - `allocs_per_iter`, `bytes_per_iter` qua `#[global_allocator]` `CountingAllocator`
//! - `peak_rss_mb` (`VmHWM` từ `/proc/self/status`)
//! - `scope_tag` minh bạch công đoạn thực thi (`FULL-CPU-PIXEL`, `FULL-GPU-SYNC`, `LAYOUT+SCENE-ONLY`, `LOGIC-ONLY`)

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;

use bench_gpui::phase1_1 as gpui_b;
use bench_ui_lab::phase1_1::{self as ui_b, UiCraftBackend};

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

fn run_timed<F>(f: F) -> (Vec<f64>, u64, u64)
where
    F: FnOnce() -> Vec<f64>,
{
    let (a0, b0) = alloc_snapshot();
    let times = f();
    let (a1, b1) = alloc_snapshot();
    (times, a1.saturating_sub(a0), b1.saturating_sub(b0))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("Usage: bench_vs_gpui <uicraft-cpu|uicraft-gpu|gpui> <scenario> [samples]");
        std::process::exit(2);
    }
    let target = args[1].as_str();
    let scenario = args[2].as_str();
    let samples: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(60);

    match (target, scenario) {
        // ==================== B2: Input & Chord Dispatch ====================
        ("uicraft-cpu", "b2_input_100") => {
            let (t, a, b) = run_timed(|| ui_b::bench_uicraft_b2_input_100(samples));
            emit(&summarize(
                "uicraft-core",
                "b2_input_100",
                "LOGIC-ONLY",
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }
        ("uicraft-cpu", "b2_input_100_into") => {
            let (t, a, b) = run_timed(|| ui_b::bench_uicraft_b2_input_100_into(samples));
            emit(&summarize(
                "uicraft-core",
                "b2_input_100_into",
                "LOGIC-ZERO-ALLOC",
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }
        ("uicraft-cpu", "b2_chord_100") => {
            let (t, a, b) = run_timed(|| ui_b::bench_uicraft_b2_chord_100(samples));
            emit(&summarize(
                "uicraft-core",
                "b2_chord_100",
                "LOGIC-ONLY",
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }
        ("gpui", "b2_input_100") => {
            let (t, a, b) = run_timed(|| gpui_b::bench_gpui_b2_input_100(samples));
            emit(&summarize(
                "gpui",
                "b2_input_100",
                "LOGIC+TEST-FLUSH",
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }
        ("gpui", "b2_chord_100") => {
            let (t, a, b) = run_timed(|| gpui_b::bench_gpui_b2_action_chord_100(samples));
            emit(&summarize(
                "gpui",
                "b2_chord_100",
                "LOGIC+TEST-FLUSH",
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }

        // ==================== B3: Dashboard Full Redraw (500 & 2,000) ====================
        ("uicraft-cpu", "b3_full_500") | ("uicraft-gpu", "b3_full_500") => {
            let be = if target == "uicraft-gpu" {
                UiCraftBackend::Gpu
            } else {
                UiCraftBackend::Cpu
            };
            let scope = if be == UiCraftBackend::Gpu {
                "FULL-GPU-SYNC"
            } else {
                "FULL-CPU-PIXEL"
            };
            let (t, a, b) = run_timed(|| ui_b::bench_uicraft_b3_dashboard_full(be, 500, samples));
            emit(&summarize(
                target,
                "b3_full_500",
                scope,
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }
        ("uicraft-cpu", "b3_full_2000") | ("uicraft-gpu", "b3_full_2000") => {
            let be = if target == "uicraft-gpu" {
                UiCraftBackend::Gpu
            } else {
                UiCraftBackend::Cpu
            };
            let scope = if be == UiCraftBackend::Gpu {
                "FULL-GPU-SYNC"
            } else {
                "FULL-CPU-PIXEL"
            };
            let (t, a, b) = run_timed(|| ui_b::bench_uicraft_b3_dashboard_full(be, 2000, samples));
            emit(&summarize(
                target,
                "b3_full_2000",
                scope,
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }
        ("gpui", "b3_full_500") => {
            let (t, a, b) = run_timed(|| gpui_b::bench_gpui_b3_dashboard_full(500, samples));
            emit(&summarize(
                "gpui",
                "b3_full_500",
                "LAYOUT+SCENE-ONLY",
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }
        ("gpui", "b3_full_2000") => {
            let (t, a, b) = run_timed(|| gpui_b::bench_gpui_b3_dashboard_full(2000, samples));
            emit(&summarize(
                "gpui",
                "b3_full_2000",
                "LAYOUT+SCENE-ONLY",
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }

        // ==================== B4: Partial Single-Widget Update (500 / 2,000 / 5,000) ====================
        ("uicraft-cpu", s @ ("b4_partial_500" | "b4_partial_2000" | "b4_partial_5000"))
        | ("uicraft-gpu", s @ ("b4_partial_500" | "b4_partial_2000" | "b4_partial_5000")) => {
            let count = match s {
                "b4_partial_500" => 500,
                "b4_partial_2000" => 2000,
                _ => 5000,
            };
            let be = if target == "uicraft-gpu" {
                UiCraftBackend::Gpu
            } else {
                UiCraftBackend::Cpu
            };
            let scope = if be == UiCraftBackend::Gpu {
                "FULL-GPU-SYNC"
            } else {
                "FULL-CPU-PIXEL"
            };
            let (a0, b0) = alloc_snapshot();
            let (t, area) = ui_b::bench_uicraft_b4_partial(be, count, samples);
            let (a1, b1) = alloc_snapshot();
            emit(&summarize(
                target,
                s,
                scope,
                t,
                a1 - a0,
                b1 - b0,
                serde_json::json!({ "damage_area_px": area }),
            ));
        }
        (
            "gpui",
            s @ ("b4_partial_500_naive" | "b4_partial_2000_naive" | "b4_partial_5000_naive"),
        ) => {
            let count = match s {
                "b4_partial_500_naive" => 500,
                "b4_partial_2000_naive" => 2000,
                _ => 5000,
            };
            let (t, a, b) = run_timed(|| gpui_b::bench_gpui_b4_partial_naive(count, samples));
            emit(&summarize(
                "gpui-naive",
                s,
                "LAYOUT+SCENE-ONLY",
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }
        (
            "gpui",
            s @ ("b4_partial_500_retained"
            | "b4_partial_2000_retained"
            | "b4_partial_5000_retained"),
        ) => {
            let count = match s {
                "b4_partial_500_retained" => 500,
                "b4_partial_2000_retained" => 2000,
                _ => 5000,
            };
            let (t, a, b) = run_timed(|| gpui_b::bench_gpui_b4_partial_retained(count, samples));
            emit(&summarize(
                "gpui-retained",
                s,
                "LAYOUT+SCENE-ONLY",
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }

        // ==================== B5: 100k x 8 Virtual Table Scroll ====================
        ("uicraft-cpu", "b5_vtable_100k") | ("uicraft-gpu", "b5_vtable_100k") => {
            let be = if target == "uicraft-gpu" {
                UiCraftBackend::Gpu
            } else {
                UiCraftBackend::Cpu
            };
            let scope = if be == UiCraftBackend::Gpu {
                "FULL-GPU-SYNC"
            } else {
                "FULL-CPU-PIXEL"
            };
            let (t, a, b) = run_timed(|| ui_b::bench_uicraft_b5_vtable_100k_scroll(be, samples));
            emit(&summarize(
                target,
                "b5_vtable_100k",
                scope,
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }
        ("gpui", "b5_vtable_100k") => {
            let (t, a, b) = run_timed(|| gpui_b::bench_gpui_b5_vtable_100k_scroll(samples));
            emit(&summarize(
                "gpui",
                "b5_vtable_100k",
                "LAYOUT+SCENE-ONLY",
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }

        // ==================== B6: Variable-Height List (10k items) ====================
        ("uicraft-cpu", "b6_varlist_10k") | ("uicraft-gpu", "b6_varlist_10k") => {
            let be = if target == "uicraft-gpu" {
                UiCraftBackend::Gpu
            } else {
                UiCraftBackend::Cpu
            };
            let scope = if be == UiCraftBackend::Gpu {
                "FULL-GPU-SYNC"
            } else {
                "FULL-CPU-PIXEL"
            };
            let (t, a, b) = run_timed(|| ui_b::bench_uicraft_b6_varlist_10k(be, samples));
            emit(&summarize(
                target,
                "b6_varlist_10k",
                scope,
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }
        ("gpui", "b6_varlist_10k") => {
            let (t, a, b) = run_timed(|| gpui_b::bench_gpui_b6_varlist_10k(samples));
            emit(&summarize(
                "gpui",
                "b6_varlist_10k",
                "LAYOUT+SCENE-ONLY",
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }

        // ==================== B7: 100k-Line Code Editor ====================
        ("uicraft-cpu", "b7_editor_100k") | ("uicraft-gpu", "b7_editor_100k") => {
            let be = if target == "uicraft-gpu" {
                UiCraftBackend::Gpu
            } else {
                UiCraftBackend::Cpu
            };
            let scope = if be == UiCraftBackend::Gpu {
                "FULL-GPU-SYNC"
            } else {
                "FULL-CPU-PIXEL"
            };
            let (a0, b0) = alloc_snapshot();
            let res = ui_b::bench_uicraft_b7_editor_100k(be, samples);
            let (a1, b1) = alloc_snapshot();
            let avg_a = (a1 - a0) / 3;
            let avg_b = (b1 - b0) / 3;
            emit(&summarize(
                target,
                "b7_editor_typing",
                scope,
                res.typing_us,
                avg_a,
                avg_b,
                serde_json::json!({}),
            ));
            emit(&summarize(
                target,
                "b7_editor_caret_blink",
                scope,
                res.caret_blink_us,
                avg_a,
                avg_b,
                serde_json::json!({ "caret_damage_area_px": res.caret_damage_area_px }),
            ));
            emit(&summarize(
                target,
                "b7_editor_scroll",
                scope,
                res.scroll_us,
                avg_a,
                avg_b,
                serde_json::json!({}),
            ));
        }
        ("gpui", "b7_editor_100k_div") => {
            let (a0, b0) = alloc_snapshot();
            let res = gpui_b::bench_gpui_b7_editor_100k_div(samples);
            let (a1, b1) = alloc_snapshot();
            let avg_a = (a1 - a0) / 3;
            let avg_b = (b1 - b0) / 3;
            emit(&summarize(
                "gpui-div",
                "b7_editor_typing",
                "LAYOUT+SCENE-ONLY",
                res.typing_us,
                avg_a,
                avg_b,
                serde_json::json!({}),
            ));
            emit(&summarize(
                "gpui-div",
                "b7_editor_caret_blink",
                "LAYOUT+SCENE-ONLY",
                res.caret_blink_us,
                avg_a,
                avg_b,
                serde_json::json!({}),
            ));
            emit(&summarize(
                "gpui-div",
                "b7_editor_scroll",
                "LAYOUT+SCENE-ONLY",
                res.scroll_us,
                avg_a,
                avg_b,
                serde_json::json!({}),
            ));
        }
        ("gpui", "b7_editor_100k_canvas") => {
            let (a0, b0) = alloc_snapshot();
            let res = gpui_b::bench_gpui_b7_editor_100k_canvas(samples);
            let (a1, b1) = alloc_snapshot();
            let avg_a = (a1 - a0) / 3;
            let avg_b = (b1 - b0) / 3;
            emit(&summarize(
                "gpui-canvas",
                "b7_editor_typing",
                "LAYOUT+SCENE-ONLY",
                res.typing_us,
                avg_a,
                avg_b,
                serde_json::json!({}),
            ));
            emit(&summarize(
                "gpui-canvas",
                "b7_editor_caret_blink",
                "LAYOUT+SCENE-ONLY",
                res.caret_blink_us,
                avg_a,
                avg_b,
                serde_json::json!({}),
            ));
            emit(&summarize(
                "gpui-canvas",
                "b7_editor_scroll",
                "LAYOUT+SCENE-ONLY",
                res.scroll_us,
                avg_a,
                avg_b,
                serde_json::json!({}),
            ));
        }

        // ==================== B8: Real AccessKit + AI-Agent ====================
        ("uicraft-cpu", s @ ("b8_a11y_100" | "b8_a11y_500")) => {
            let count = if s == "b8_a11y_100" { 100 } else { 500 };
            let (a0, b0) = alloc_snapshot();
            let (t, nodes) = ui_b::bench_uicraft_b8_a11y(count, samples);
            let (a1, b1) = alloc_snapshot();
            emit(&summarize(
                "uicraft-a11y",
                s,
                "A11Y+AUDIT+ACCESSKIT",
                t,
                a1 - a0,
                b1 - b0,
                serde_json::json!({ "accesskit_nodes": nodes }),
            ));

            let (snap_t, obs_t, snap_bytes, delta_bytes) =
                ui_b::bench_uicraft_b8_agent_snapshot_and_observe(count, samples);
            emit(&summarize(
                "uicraft-agent-snapshot",
                &format!("{s}_agent_snapshot"),
                "AGENT-JSON",
                snap_t,
                0,
                0,
                serde_json::json!({ "json_bytes": snap_bytes }),
            ));
            emit(&summarize(
                "uicraft-agent-observe",
                &format!("{s}_agent_observe"),
                "AGENT-DELTA-JSON",
                obs_t,
                0,
                0,
                serde_json::json!({ "json_bytes": delta_bytes }),
            ));
        }
        ("gpui", s @ ("b8_a11y_100" | "b8_a11y_500")) => {
            let count = if s == "b8_a11y_100" { 100 } else { 500 };
            let (a0, b0) = alloc_snapshot();
            let (t, nodes) = gpui_b::bench_gpui_b8_a11y(count, samples);
            let (a1, b1) = alloc_snapshot();
            emit(&summarize(
                "gpui-a11y",
                s,
                "LAYOUT+SCENE+ACCESSKIT",
                t,
                a1 - a0,
                b1 - b0,
                serde_json::json!({ "accesskit_nodes": nodes }),
            ));
        }

        // ==================== B9: 100 Springs + 500 Tree Churn ====================
        ("uicraft-cpu", "b9_springs_100") | ("uicraft-gpu", "b9_springs_100") => {
            let be = if target == "uicraft-gpu" {
                UiCraftBackend::Gpu
            } else {
                UiCraftBackend::Cpu
            };
            let scope = if be == UiCraftBackend::Gpu {
                "FULL-GPU-SYNC"
            } else {
                "FULL-CPU-PIXEL"
            };
            let (t, a, b) = run_timed(|| ui_b::bench_uicraft_b9_springs_100(be, samples));
            emit(&summarize(
                target,
                "b9_springs_100",
                scope,
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }
        ("gpui", "b9_springs_100") => {
            let (t, a, b) = run_timed(|| gpui_b::bench_gpui_b9_springs_100(samples));
            emit(&summarize(
                "gpui",
                "b9_springs_100",
                "LAYOUT+SCENE-ONLY",
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }
        ("uicraft-cpu", "b9_churn_500") | ("uicraft-gpu", "b9_churn_500") => {
            let be = if target == "uicraft-gpu" {
                UiCraftBackend::Gpu
            } else {
                UiCraftBackend::Cpu
            };
            let scope = if be == UiCraftBackend::Gpu {
                "FULL-GPU-SYNC"
            } else {
                "FULL-CPU-PIXEL"
            };
            let (t, a, b) = run_timed(|| ui_b::bench_uicraft_b9_tree_churn_500(be, samples));
            emit(&summarize(
                target,
                "b9_churn_500",
                scope,
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }
        ("gpui", "b9_churn_500") => {
            let (t, a, b) = run_timed(|| gpui_b::bench_gpui_b9_tree_churn_500(samples));
            emit(&summarize(
                "gpui",
                "b9_churn_500",
                "LAYOUT+SCENE-ONLY",
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }

        // ==================== Gap-Fix Idiomatic Fast Paths (G2–G4) ====================
        (
            "uicraft-cpu" | "uicraft-gpu",
            s @ ("b4_partial_500_retained"
            | "b4_partial_2000_retained"
            | "b4_partial_5000_retained"),
        ) => {
            let count = match s {
                "b4_partial_500_retained" => 500,
                "b4_partial_2000_retained" => 2000,
                _ => 5000,
            };
            let be = if target == "uicraft-gpu" {
                UiCraftBackend::Gpu
            } else {
                UiCraftBackend::Cpu
            };
            let scope = if be == UiCraftBackend::Gpu {
                "RETAINED+GPU-SYNC"
            } else {
                "RETAINED+CPU-PIXEL"
            };
            let (a0, b0) = alloc_snapshot();
            let (t, area) = ui_b::bench_uicraft_b4_partial_retained(be, count, samples);
            let (a1, b1) = alloc_snapshot();
            emit(&summarize(
                target,
                s,
                scope,
                t,
                a1.saturating_sub(a0),
                b1.saturating_sub(b0),
                serde_json::json!({ "damage_area_px": area }),
            ));
        }
        ("uicraft-cpu" | "uicraft-gpu", "b6_varlist_10k_virt") => {
            let be = if target == "uicraft-gpu" {
                UiCraftBackend::Gpu
            } else {
                UiCraftBackend::Cpu
            };
            let scope = if be == UiCraftBackend::Gpu {
                "FULL-GPU-SYNC"
            } else {
                "FULL-CPU-PIXEL"
            };
            let (t, a, b) = run_timed(|| ui_b::bench_uicraft_b6_varlist_10k_virt(be, samples));
            emit(&summarize(
                target,
                "b6_varlist_10k_virt",
                scope,
                t,
                a,
                b,
                serde_json::json!({}),
            ));
        }

        _ => {
            eprintln!("Unknown target/scenario: {target} {scenario}");
            std::process::exit(2);
        }
    }
}
