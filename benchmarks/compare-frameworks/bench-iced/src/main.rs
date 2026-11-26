//! Phase 1.3 Isolated Benchmark Runner (`iced 0.14.0`: `iced-cpu` `tiny-skia` & `iced-gpu` `wgpu`).

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;

use bench_iced::{self as iced_b, CpuHarness, IcedBackendHarness};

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

fn run_with_harness<H: IcedBackendHarness>(
    mut harness: H,
    fw_label: &str,
    scope_tag: &str,
    scenario: &str,
    samples: usize,
) where
    H::Renderer: 'static,
{
    match scenario {
        "smoke" => {
            let area = iced_b::run_iced_smoke(&mut harness);
            let _ = std::hint::black_box(area);
        }
        "b3_full_500" | "b3_full_2000" => {
            let count = if scenario == "b3_full_500" { 500 } else { 2000 };
            let (a0, b0) = alloc_snapshot();
            let t = iced_b::bench_iced_b3_dashboard_full(&mut harness, count, samples);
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
        s @ ("b4_partial_500_naive" | "b4_partial_2000_naive" | "b4_partial_5000_naive") => {
            let count = match s {
                "b4_partial_500_naive" => 500,
                "b4_partial_2000_naive" => 2000,
                _ => 5000,
            };
            let (a0, b0) = alloc_snapshot();
            let (t, area) = iced_b::bench_iced_b4_partial_naive(&mut harness, count, samples);
            let (a1, b1) = alloc_snapshot();
            emit(&summarize(
                &format!("{fw_label}-naive"),
                s,
                scope_tag,
                t,
                a1 - a0,
                b1 - b0,
                serde_json::json!({ "damage_area_px": area }),
            ));
        }
        s @ ("b4_partial_500_lazy" | "b4_partial_2000_lazy" | "b4_partial_5000_lazy") => {
            let count = match s {
                "b4_partial_500_lazy" => 500,
                "b4_partial_2000_lazy" => 2000,
                _ => 5000,
            };
            let (a0, b0) = alloc_snapshot();
            let (t, area) = iced_b::bench_iced_b4_partial_lazy(&mut harness, count, samples);
            let (a1, b1) = alloc_snapshot();
            emit(&summarize(
                &format!("{fw_label}-lazy"),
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
            let t = iced_b::bench_iced_b5_vtable_100k_scroll(&mut harness, samples);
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
            let t = iced_b::bench_iced_b6_varlist_10k(&mut harness, samples);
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
            let res = iced_b::bench_iced_b7_editor_100k(&mut harness, samples);
            let (a1, b1) = alloc_snapshot();
            let avg_a = (a1 - a0) / 3;
            let avg_b = (b1 - b0) / 3;
            emit(&summarize(
                fw_label,
                "b7_editor_typing",
                scope_tag,
                res.typing_us,
                avg_a,
                avg_b,
                serde_json::json!({}),
            ));
            emit(&summarize(
                fw_label,
                "b7_editor_caret_blink",
                scope_tag,
                res.caret_blink_us,
                avg_a,
                avg_b,
                serde_json::json!({ "caret_damage_area_px": res.caret_damage_area_px }),
            ));
            emit(&summarize(
                fw_label,
                "b7_editor_scroll",
                scope_tag,
                res.scroll_us,
                avg_a,
                avg_b,
                serde_json::json!({}),
            ));
        }
        "b7_text_editor_1k" => {
            let (a0, b0) = alloc_snapshot();
            let t = iced_b::bench_iced_b7_text_editor_1k_probe(&mut harness, samples);
            let (a1, b1) = alloc_snapshot();
            emit(&summarize(
                &format!("{fw_label}-text-editor-1k"),
                "b7_text_editor_1k_typing",
                scope_tag,
                t,
                a1 - a0,
                b1 - b0,
                serde_json::json!({ "lines": 1000 }),
            ));
        }
        "b9_springs_100" => {
            let (a0, b0) = alloc_snapshot();
            let t = iced_b::bench_iced_b9_springs_100(&mut harness, samples);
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
            let t = iced_b::bench_iced_b9_tree_churn_500(&mut harness, samples);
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
        _ => {
            eprintln!("Unknown scenario: {scenario}");
            std::process::exit(2);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 {
        eprintln!("Usage: bench-iced <cpu|gpu> <scenario> [samples]");
        std::process::exit(2);
    }
    let backend = args[1].as_str();
    let scenario = args[2].as_str();
    let samples: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(50);

    if scenario == "b2_input_100" {
        let (a0, b0) = alloc_snapshot();
        let t = iced_b::bench_iced_b2_input_100(samples);
        let (a1, b1) = alloc_snapshot();
        emit(&summarize(
            "iced",
            "b2_input_100",
            "ELM-UI-UPDATE",
            t,
            a1 - a0,
            b1 - b0,
            serde_json::json!({}),
        ));
        return;
    }

    match backend {
        "cpu" => run_with_harness(
            CpuHarness::new(),
            "iced-cpu",
            "FULL-CPU-PIXEL",
            scenario,
            samples,
        ),
        #[cfg(feature = "gpu")]
        "gpu" => run_with_harness(
            iced_b::GpuHarness::new(),
            "iced-gpu-radv",
            "FULL-GPU-SYNC",
            scenario,
            samples,
        ),
        _ => {
            eprintln!("Unsupported backend: {backend}");
            std::process::exit(2);
        }
    }
}
