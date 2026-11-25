//! Minimal binary for measuring `egui 0.37` footprint.
fn main() {
    let mut a11y = bench_egui::EguiA11yBench::new(500);
    let nodes = a11y.run_a11y_frame();
    let mut dash = bench_egui::EguiDashboard500Bench::new();
    let prims = dash.render_dashboard_500();
    println!("egui: a11y_nodes={nodes} primitives={prims}");
}
