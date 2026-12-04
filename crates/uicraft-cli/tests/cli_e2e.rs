//! E2E integration tests for `uicraft-cli` and the embedded Geist registry.
//!
//! Verifies:
//! 1. Both embedded TOML themes (`geist-dark`, `geist-light`) parse cleanly via `StyleSheet::from_toml`
//!    and pass WCAG AA/AAA contrast checks.
//! 2. `uicraft new`, `uicraft list`, `uicraft add` (single + `--all` + overwrite protection + `--force`),
//!    `uicraft theme`, and `uicraft doctor` all work cleanly.
//! 3. A real generated app with **ALL 75 component recipes installed** compiles and passes `cargo test`
//!    (including WAI-ARIA 1.2 `audit_semantics_tree`!).

use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use uicraft_cli::registry::{COMPONENTS, THEMES};
use uicraft_cli::run_cli;
use uicraft_runtime::{StyleSheet, WcagLevel, meets_wcag};

fn s(items: &[&str]) -> Vec<String> {
    items.iter().map(|x| (*x).to_string()).collect()
}

fn unique_temp_dir(prefix: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = std::env::temp_dir().join(format!(
        "uicraft_cli_{prefix}_{}_{nanos}",
        std::process::id()
    ));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

#[test]
fn all_registry_themes_parse_and_meet_wcag_contrast() {
    assert_eq!(THEMES.len(), 2);
    assert_eq!(COMPONENTS.len(), 75);

    for preset in THEMES {
        let sheet = StyleSheet::from_toml(preset.toml)
            .unwrap_or_else(|e| panic!("theme `{}` failed to parse: {e}", preset.name));
        let canvas = sheet.color("canvas").expect("canvas color");
        let fg = sheet.color("fg").expect("fg color");
        let primary_bg = sheet.color("primary_bg").expect("primary_bg");
        let primary_fg = sheet.color("primary_fg").expect("primary_fg");

        assert!(
            meets_wcag(fg, canvas, WcagLevel::AaaNormal),
            "theme `{}` fg on canvas should meet WCAG AAA",
            preset.name
        );
        assert!(
            meets_wcag(primary_fg, primary_bg, WcagLevel::AaaNormal),
            "theme `{}` primary_fg on primary_bg should meet WCAG AAA",
            preset.name
        );
    }
}

#[test]
fn cli_list_help_version_and_error_handling() {
    let help = run_cli(&s(&["--help"])).expect("help");
    assert!(help.contains("uicraft"));
    assert!(help.contains("new"));
    assert!(help.contains("add"));

    let ver = run_cli(&s(&["--version"])).expect("version");
    assert!(ver.starts_with("uicraft 0.1.0"));

    let list = run_cli(&s(&["list"])).expect("list");
    for c in COMPONENTS {
        assert!(list.contains(c.name), "list missing {}", c.name);
    }
    for t in THEMES {
        assert!(list.contains(t.name), "list missing {}", t.name);
    }

    assert!(run_cli(&s(&["unknown-cmd"])).is_err());
    assert!(run_cli(&s(&["new", "123bad"])).is_err());
    assert!(run_cli(&s(&["add", "does-not-exist"])).is_err());
    assert!(run_cli(&s(&["theme", "does-not-exist"])).is_err());
}

#[test]
fn scaffolded_app_with_all_75_recipes_compiles_and_passes_tests() {
    let temp_root = unique_temp_dir("e2e");
    let workspace_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("crates/")
        .parent()
        .expect("workspace root")
        .to_path_buf();
    let uicraft_crate_path = workspace_root.join("crates/uicraft");

    let new_out = run_cli(&s(&[
        "new",
        "demo-app",
        "--dir",
        temp_root.to_str().unwrap(),
        "--uicraft-path",
        uicraft_crate_path.to_str().unwrap(),
        "--theme",
        "geist-dark",
    ]))
    .expect("uicraft new");
    assert!(new_out.contains("Created UICraft app `demo-app`"));

    let app_dir = temp_root.join("demo-app");

    // Verify overwrite protection respects user edits ("own your code").
    let btn_path = app_dir.join("src/ui/button.rs");
    let custom_marker = "// USER CUSTOMIZED BUTTON\n";
    let original_btn = fs::read_to_string(&btn_path).expect("read button.rs");
    fs::write(&btn_path, format!("{custom_marker}{original_btn}")).expect("edit button.rs");

    let skip_out = run_cli(&s(&["add", "button", "--dir", app_dir.to_str().unwrap()]))
        .expect("add without force");
    assert!(skip_out.contains("already exists"));
    assert!(
        fs::read_to_string(&btn_path)
            .expect("read")
            .starts_with(custom_marker)
    );

    // Install ALL 75 recipes with --force (also tests kebab-case & snake_case modules).
    let add_all_out = run_cli(&s(&[
        "add",
        "--all",
        "--force",
        "--dir",
        app_dir.to_str().unwrap(),
    ]))
    .expect("add --all --force");
    assert!(add_all_out.contains("code_editor.rs"));
    assert!(add_all_out.contains("spinner.rs"));
    assert!(add_all_out.contains("sidebar.rs"));
    assert!(add_all_out.contains("status_bar.rs"));
    assert!(add_all_out.contains("copy_button.rs"));
    assert!(add_all_out.contains("description_list.rs"));
    assert!(
        !fs::read_to_string(&btn_path)
            .expect("read")
            .starts_with(custom_marker)
    );

    // Switch theme and run doctor.
    let theme_out = run_cli(&s(&[
        "theme",
        "geist-light",
        "--dir",
        app_dir.to_str().unwrap(),
    ]))
    .expect("theme geist-light");
    assert!(theme_out.contains("geist-light"));

    let doctor_out = run_cli(&s(&["doctor", "--dir", app_dir.to_str().unwrap()])).expect("doctor");
    assert!(doctor_out.contains("All checks passed."));

    // Reuse workspace Cargo.lock + a dedicated cache dir under workspace/target so offline compilation is fast & deterministic.
    fs::copy(
        workspace_root.join("Cargo.lock"),
        app_dir.join("Cargo.lock"),
    )
    .expect("copy workspace Cargo.lock");
    let e2e_target_dir = workspace_root.join("target/cli-e2e-cache");
    let status = Command::new("cargo")
        .arg("test")
        .arg("--offline")
        .arg("--manifest-path")
        .arg(app_dir.join("Cargo.toml"))
        .env("CARGO_TARGET_DIR", &e2e_target_dir)
        .current_dir(&app_dir)
        .output()
        .expect("run cargo test on generated app");

    assert!(
        status.status.success(),
        "Generated app failed `cargo test`!\nSTDOUT:\n{}\nSTDERR:\n{}",
        String::from_utf8_lossy(&status.stdout),
        String::from_utf8_lossy(&status.stderr),
    );

    let _ = fs::remove_dir_all(&temp_root);
}
