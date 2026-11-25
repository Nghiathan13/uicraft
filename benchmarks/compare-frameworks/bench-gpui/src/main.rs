//! Minimal binary for measuring `gpui-ce 0.3.0` footprint.
fn main() {
    let (vrows, dash) = bench_gpui::run_gpui_smoke();
    println!("gpui: visible_table_rows={vrows} dashboard_widgets={dash}");
}
