//! Minimal binary for measuring `ui-lab` (GPU + Software + Agent) footprint & adapter info.
//! Pass `--software-only` to measure Peak RSS without initializing the Vulkan/GPU driver.
fn main() {
    let sw_only = std::env::args().any(|a| a == "--software-only");
    let nodes = bench_ui_lab::run_a11y_pipeline(500);
    let mut sw = bench_ui_lab::UiLabSoftwareBench::new();
    let drawn_sw = sw.render_dashboard_500();
    if sw_only {
        println!("ui-lab (software-only): a11y_nodes={nodes} sw_widgets={drawn_sw}");
        return;
    }
    match bench_ui_lab::UiLabGpuBench::try_new() {
        Ok(mut gpu) => {
            let quads = gpu.render_dashboard_500();
            println!(
                "ui-lab: a11y_nodes={nodes} sw_widgets={drawn_sw} gpu_adapter=\"{}\" gpu_quads={quads}",
                gpu.adapter_name()
            );
        }
        Err(e) => {
            println!("ui-lab: a11y_nodes={nodes} sw_widgets={drawn_sw} gpu_unavailable=\"{e}\"");
        }
    }
}
