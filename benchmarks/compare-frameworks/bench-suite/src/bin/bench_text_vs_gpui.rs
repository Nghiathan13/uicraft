//! Benchmark đối đầu trực diện Wave 8 Pha 8.4:
//! `ui-lab` (B-Tree Rope + LineLayoutCache + Exact Pixel Damage trên CPU & GPU)
//! vs `gpui-ce 0.3.0` trên cùng tài liệu **100.000 dòng Rust** (`1280×720`).

fn read_vm_hwm_kb() -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in status.lines() {
        if let Some(rest) = line.strip_prefix("VmHWM:") {
            let kb = rest.split_whitespace().next()?.parse::<u64>().ok()?;
            return Some(kb);
        }
    }
    None
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "all".into());
    let iters: usize = std::env::args()
        .nth(2)
        .and_then(|s| s.parse().ok())
        .unwrap_or(60);

    match mode.as_str() {
        "ui-lab" | "ui-lab-cpu" => {
            let include_gpu = mode == "ui-lab";
            let r = bench_ui_lab::run_ui_lab_100k_editor_bench(iters, include_gpu);
            let rss_mb = read_vm_hwm_kb().unwrap_or(0) as f64 / 1024.0;
            println!(
                "=== {mode} (Wave 8: Rope + LineLayoutCache + Exact Pixel Damage, {iters} iters) ==="
            );
            println!("rope_edit_ns={:.1}", r.rope_edit_ns);
            println!("typing_cpu_us={:.1}", r.typing_cpu_us);
            println!(
                "typing_gpu_us={}",
                r.typing_gpu_us.map_or("N/A".into(), |v| format!("{v:.1}"))
            );
            println!("caret_blink_cpu_us={:.1}", r.caret_blink_cpu_us);
            println!(
                "caret_blink_gpu_us={}",
                r.caret_blink_gpu_us
                    .map_or("N/A".into(), |v| format!("{v:.1}"))
            );
            println!("scroll_cpu_us={:.1}", r.scroll_cpu_us);
            println!(
                "scroll_gpu_us={}",
                r.scroll_gpu_us.map_or("N/A".into(), |v| format!("{v:.1}"))
            );
            println!("caret_damage_area_px={}", r.caret_damage_area_px);
            println!("peak_rss_mb={rss_mb:.2}");
        }
        "gpui" => {
            let r = bench_gpui::run_gpui_100k_editor_bench(iters);
            let rss_mb = read_vm_hwm_kb().unwrap_or(0) as f64 / 1024.0;
            println!("=== gpui-ce 0.3.0 (100k-line Editor, {iters} iters) ===");
            println!("typing_us={:.1}", r.typing_us);
            println!("caret_blink_us={:.1}", r.caret_blink_us);
            println!("scroll_us={:.1}", r.scroll_us);
            println!("peak_rss_mb={rss_mb:.2}");
        }
        _ => {
            let u = bench_ui_lab::run_ui_lab_100k_editor_bench(iters, true);
            let g = bench_gpui::run_gpui_100k_editor_bench(iters);
            println!("ui-lab: {u:#?}");
            println!("gpui:   {g:#?}");
        }
    }
}
