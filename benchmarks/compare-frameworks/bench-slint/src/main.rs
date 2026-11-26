//! Phase 1.4 Isolated Benchmark Runner (`Slint 1.19.1`: `slint-cpu` & `slint-gpu-radv` `wgpu-30`).

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;

use bench_slint::{self as sb, CpuHarness, SlintBackendHarness};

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

fn run_with_harness<H: SlintBackendHarness>(
    mut harness: H,
    fw_label: &str,
    scope_tag: &str,
    scenario: &str,
    samples: usize,
) {
    match scenario {
        "smoke" => {
            let area = sb::run_slint_smoke(&mut harness);
            let _ = std::hint::black_box(area);
            println!(
                "{}",
                serde_json::json!({ "peak_rss_mb": read_vm_hwm_mb(), "damage_area_px": area })
            );
        }
        "b3_full_500" | "b3_full_2000" => {
            let count = if scenario == "b3_full_500" { 500 } else { 2000 };
            let (a0, b0) = alloc_snapshot();
            let t = sb::bench_slint_b3_dashboard_full(&mut harness, count, samples);
            let (a1, b1) = alloc_snapshot();
            emit(&summarize(
                fw_label,
                scenario,
                scope_tag,
                t,
                a1 - a0,
                b1 - b0,
                serde_json::json!({}),
            ));
        }
        s @ ("b4_partial_500" | "b4_partial_2000" | "b4_partial_5000") => {
            let count = match s {
                "b4_partial_500" => 500,
                "b4_partial_2000" => 2000,
                _ => 5000,
            };
            let (a0, b0) = alloc_snapshot();
            let (t, area) = sb::bench_slint_b4_partial(&mut harness, count, samples);
            let (a1, b1) = alloc_snapshot();
            emit(&summarize(
                fw_label,
                s,
                scope_tag,
                t,
                a1 - a0,
                b1 - b0,
                serde_json::json!({ "damage_area_px": area }),
            ));
        }
        "b5_vtable_100k" => {
            let (a0, b0) = alloc_snapshot();
            let t = sb::bench_slint_b5_vtable_100k(&mut harness, samples);
            let (a1, b1) = alloc_snapshot();
            emit(&summarize(
                fw_label,
                scenario,
                scope_tag,
                t,
                a1 - a0,
                b1 - b0,
                serde_json::json!({}),
            ));
        }
        "b6_varlist_10k" => {
            let (a0, b0) = alloc_snapshot();
            let t = sb::bench_slint_b6_varlist_10k(&mut harness, samples);
            let (a1, b1) = alloc_snapshot();
            emit(&summarize(
                fw_label,
                scenario,
                scope_tag,
                t,
                a1 - a0,
                b1 - b0,
                serde_json::json!({}),
            ));
        }
        "b7_editor_100k" => {
            let (a0, b0) = alloc_snapshot();
            let ed = sb::bench_slint_b7_editor_100k(&mut harness, samples);
            let (a1, b1) = alloc_snapshot();
            let total_iters =
                (ed.typing_us.len() + ed.caret_blink_us.len() + ed.scroll_us.len()).max(1) as u64;
            let avg_a = (a1 - a0) / total_iters;
            let avg_b = (b1 - b0) / total_iters;
            emit(&summarize(
                fw_label,
                "b7_editor_typing",
                scope_tag,
                ed.typing_us,
                avg_a * samples as u64,
                avg_b * samples as u64,
                serde_json::json!({}),
            ));
            emit(&summarize(
                fw_label,
                "b7_editor_caret_blink",
                scope_tag,
                ed.caret_blink_us,
                avg_a * samples as u64,
                avg_b * samples as u64,
                serde_json::json!({ "caret_damage_area_px": ed.caret_damage_area_px }),
            ));
            emit(&summarize(
                fw_label,
                "b7_editor_scroll",
                scope_tag,
                ed.scroll_us,
                avg_a * samples as u64,
                avg_b * samples as u64,
                serde_json::json!({}),
            ));
        }
        "b7_text_edit_1k" => {
            let (a0, b0) = alloc_snapshot();
            let t = sb::bench_slint_b7_text_edit_1k_probe(&mut harness, samples);
            let (a1, b1) = alloc_snapshot();
            emit(&summarize(
                &format!("{fw_label}-text-edit-1k"),
                "b7_text_edit_1k_typing",
                scope_tag,
                t,
                a1 - a0,
                b1 - b0,
                serde_json::json!({ "lines": 1000 }),
            ));
        }
        "b9_springs_100" => {
            let (a0, b0) = alloc_snapshot();
            let t = sb::bench_slint_b9_springs_100(&mut harness, samples);
            let (a1, b1) = alloc_snapshot();
            emit(&summarize(
                fw_label,
                scenario,
                scope_tag,
                t,
                a1 - a0,
                b1 - b0,
                serde_json::json!({}),
            ));
        }
        "b9_churn_500" => {
            let (a0, b0) = alloc_snapshot();
            let t = sb::bench_slint_b9_tree_churn_500(&mut harness, samples);
            let (a1, b1) = alloc_snapshot();
            emit(&summarize(
                fw_label,
                scenario,
                scope_tag,
                t,
                a1 - a0,
                b1 - b0,
                serde_json::json!({}),
            ));
        }
        other => panic!("unknown scenario `{other}`"),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("Usage: bench-slint <cpu|gpu|a11y> <scenario> [samples]");
        std::process::exit(2);
    }
    let backend = args[1].as_str();
    let scenario = args[2].as_str();
    let samples: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(40);

    if scenario == "b2_input_100" {
        let mut harness = CpuHarness::init_platform();
        let (a0, b0) = alloc_snapshot();
        let t = sb::bench_slint_b2_input_100(&mut harness, samples);
        let (a1, b1) = alloc_snapshot();
        emit(&summarize(
            "slint",
            "b2_input_100",
            "SLINT-EVENT-DISPATCH",
            t,
            a1 - a0,
            b1 - b0,
            serde_json::json!({}),
        ));
        return;
    }

    if backend == "a11y" {
        #[cfg(feature = "a11y-testing")]
        {
            let count = if scenario == "b8_a11y_100" { 100 } else { 500 };
            let (a0, b0) = alloc_snapshot();
            let (t, nodes) = sb::bench_slint_b8_a11y(count, samples);
            let (a1, b1) = alloc_snapshot();
            emit(&summarize(
                "slint-a11y",
                scenario,
                "SLINT-TESTING-A11Y",
                t,
                a1 - a0,
                b1 - b0,
                serde_json::json!({ "accessible_nodes": nodes }),
            ));
            return;
        }
        #[cfg(not(feature = "a11y-testing"))]
        panic!("bench-slint built without `a11y-testing` feature");
    }

    match backend {
        "cpu" => {
            let harness = CpuHarness::init_platform();
            run_with_harness(harness, "slint-cpu", "FULL-CPU-PIXEL", scenario, samples);
        }
        "gpu" => {
            #[cfg(feature = "gpu")]
            {
                let harness = sb::GpuHarness::init_platform();
                run_with_harness(
                    harness,
                    "slint-gpu-radv",
                    "FULL-GPU-SYNC",
                    scenario,
                    samples,
                );
            }
            #[cfg(not(feature = "gpu"))]
            panic!("bench-slint built without `gpu` feature");
        }
        other => panic!("unknown backend `{other}`"),
    }
}
