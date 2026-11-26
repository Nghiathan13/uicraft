use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());

    println!("cargo:rerun-if-changed=ui/bench.slint");
    println!("cargo:rerun-if-changed=ui/a11y.slint");

    // Compile main benchmark components with zero debug-info overhead.
    slint_build::compile_with_output_path(
        manifest_dir.join("ui/bench.slint"),
        out_dir.join("bench_ui.rs"),
        slint_build::CompilerConfiguration::new(),
    )
    .expect("compile ui/bench.slint");

    // Compile B8 accessibility component with debug info for ElementHandle traversal.
    slint_build::compile_with_output_path(
        manifest_dir.join("ui/a11y.slint"),
        out_dir.join("a11y_ui.rs"),
        slint_build::CompilerConfiguration::new().with_debug_info(true),
    )
    .expect("compile ui/a11y.slint");
}
