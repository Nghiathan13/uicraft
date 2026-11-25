//! Fair, heavy Criterion benchmark suite comparing:
//! `ui-lab (Software CPU)` vs `ui-lab (GPU wgpu 30)` vs `egui 0.37` vs `gpui-ce 0.3.0`
//! on identical 1280×720 workloads with real Vietnamese text, rounded borders, clipping & A11y!

use std::hint::black_box;
use std::time::Duration;

use bench_egui::{EguiA11yBench, EguiDashboard500Bench, EguiListBench, EguiVirtualTableBench};
use bench_gpui::{GpuiSteadyMode, bench_gpui_steady_frames};
use bench_ui_lab::{
    UiLabGpuBench, UiLabGpuPartialBench, UiLabListBench, UiLabPartialBench, UiLabSoftwareBench,
    run_a11y_pipeline, run_agent_snapshot,
};
use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};

fn bench_event_dispatch(c: &mut Criterion) {
    let mut group = c.benchmark_group("1_event_dispatch_100_steps");
    group.sample_size(20);
    group.measurement_time(Duration::from_secs(3));

    group.bench_function("ui_lab_listbox", |b| {
        let mut bench = UiLabListBench::new(100);
        b.iter(|| black_box(bench.step_events(100)));
    });

    group.bench_function("egui_immediate_mode", |b| {
        let mut bench = EguiListBench::new(100);
        b.iter(|| black_box(bench.step_events(100)));
    });

    group.bench_function("gpui_visual_test_ctx", |b| {
        b.iter_custom(|iters| bench_gpui_steady_frames(iters, GpuiSteadyMode::Event100));
    });

    group.finish();
}

fn bench_virtual_table_100k_x8(c: &mut Criterion) {
    let mut group = c.benchmark_group("2_virtual_table_100k_x8_1280x720");
    group.sample_size(20);
    group.measurement_time(Duration::from_secs(3));

    group.bench_function("ui_lab_software_cpu_with_text", |b| {
        let mut bench = UiLabSoftwareBench::new();
        b.iter(|| black_box(bench.render_virtual_table_100k_x8()));
    });

    group.bench_function("ui_lab_gpu_wgpu_with_text", |b| {
        let mut gpu = UiLabGpuBench::try_new().expect("GPU adapter required");
        b.iter(|| black_box(gpu.render_virtual_table_100k_x8()));
    });

    group.bench_function("egui_show_rows_with_text_tessellate", |b| {
        let mut bench = EguiVirtualTableBench::new();
        b.iter(|| black_box(bench.render_virtual_table_100k_x8()));
    });

    group.bench_function("gpui_uniform_list_with_text", |b| {
        b.iter_custom(|iters| bench_gpui_steady_frames(iters, GpuiSteadyMode::VirtualTable100kX8));
    });

    group.finish();
}

fn bench_accessibility(c: &mut Criterion) {
    let mut group = c.benchmark_group("3_accessibility_tree_update");
    group.sample_size(20);
    group.measurement_time(Duration::from_secs(3));

    for count in [100usize, 500] {
        group.bench_with_input(
            BenchmarkId::new("ui_lab_aria_audit_plus_accesskit", count),
            &count,
            |b, &n| {
                b.iter(|| black_box(run_a11y_pipeline(n)));
            },
        );

        group.bench_with_input(
            BenchmarkId::new("ui_lab_agent_snapshot", count),
            &count,
            |b, &n| {
                b.iter(|| black_box(run_agent_snapshot(n)));
            },
        );

        group.bench_with_input(
            BenchmarkId::new("egui_accesskit_frame", count),
            &count,
            |b, &n| {
                let mut bench = EguiA11yBench::new(n);
                b.iter(|| black_box(bench.run_a11y_frame()));
            },
        );
    }

    group.finish();
}

fn bench_heavy_dashboard_500(c: &mut Criterion) {
    let mut group = c.benchmark_group("4_heavy_dashboard_500_widgets_text_1280x720");
    group.sample_size(20);
    group.measurement_time(Duration::from_secs(3));

    group.bench_function("ui_lab_software_cpu_raster", |b| {
        let mut bench = UiLabSoftwareBench::new();
        b.iter(|| black_box(bench.render_dashboard_500()));
    });

    group.bench_function("ui_lab_gpu_wgpu_sdf_atlas", |b| {
        let mut gpu = UiLabGpuBench::try_new().expect("GPU adapter required");
        b.iter(|| black_box(gpu.render_dashboard_500()));
    });

    group.bench_function("egui_layout_plus_cpu_tessellate", |b| {
        let mut bench = EguiDashboard500Bench::new();
        b.iter(|| black_box(bench.render_dashboard_500()));
    });

    group.bench_function("gpui_layout_prepaint_paint_scene", |b| {
        b.iter_custom(|iters| bench_gpui_steady_frames(iters, GpuiSteadyMode::Dashboard500));
    });

    group.finish();
}

fn bench_partial_single_widget_update(c: &mut Criterion) {
    let mut group = c.benchmark_group("5_partial_single_widget_dirty_500_dashboard");
    group.sample_size(20);
    group.measurement_time(Duration::from_secs(3));

    group.bench_function("ui_lab_partial_cpu_exact_damage", |b| {
        let mut bench = UiLabPartialBench::new();
        b.iter(|| black_box(bench.step_partial_cpu()));
    });

    group.bench_function("ui_lab_partial_gpu_wgpu_scissor", |b| {
        let mut gpu = UiLabGpuPartialBench::try_new().expect("GPU adapter required");
        b.iter(|| black_box(gpu.step_partial_gpu()));
    });

    group.finish();
}

criterion_group!(
    benches,
    bench_event_dispatch,
    bench_virtual_table_100k_x8,
    bench_accessibility,
    bench_heavy_dashboard_500,
    bench_partial_single_widget_update
);
criterion_main!(benches);
