//! **UICraft CLI (`uicraft`)** — Vercel / `shadcn`-style project scaffolder & copy-paste component registry.
//!
//! Zero external runtime dependencies: embeds all Geist component recipes, TOML theme presets,
//! and `SKILL.md` directly into the binary so it runs instantaneously offline.

pub mod registry;

use std::fs;
use std::path::{Path, PathBuf};

use crate::registry::{
    COMPONENTS, ICONS_SOURCE, SKILL_MD_SOURCE, THEMES, TOKENS_SOURCE, find_component, find_theme,
};

const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Executes a CLI invocation (`args` excluding `argv[0]`) and returns formatted stdout on success.
pub fn run_cli(args: &[String]) -> Result<String, String> {
    let Some(cmd) = args.first().map(String::as_str) else {
        return Ok(help_text());
    };

    match cmd {
        "-h" | "--help" | "help" => Ok(help_text()),
        "-V" | "--version" | "version" => Ok(format!("uicraft {VERSION}\n")),
        "list" | "ls" => Ok(cmd_list()),
        "new" | "init" => cmd_new(&args[1..]),
        "add" => cmd_add(&args[1..]),
        "theme" => cmd_theme(&args[1..]),
        "doctor" => cmd_doctor(&args[1..]),
        other => Err(format!(
            "Unknown command `{other}`.\n\nRun `uicraft --help` for usage."
        )),
    }
}

fn help_text() -> String {
    format!(
        "\
uicraft {VERSION} — Unstyled headless, AI-native UI CLI & component registry

USAGE:
    uicraft <COMMAND> [OPTIONS]

COMMANDS:
    new <name>       Scaffold a ready-to-run UICraft desktop app with live TOML hot-reload & SKILL.md
    add <names...>   Copy styled Geist component recipes into `src/ui/` (you own the code!)
    list             List all available registry components and theme presets
    theme <preset>   Write or switch `styles/theme.toml` (geist-dark | geist-light)
    doctor           Validate a UICraft project's files and theme configuration

OPTIONS:
    -h, --help       Show this help message
    -V, --version    Print CLI version

EXAMPLES:
    uicraft new my-app --uicraft-path ../ui/crates/uicraft
    uicraft add button input dialog code-editor
    uicraft add --all
    uicraft theme geist-light
"
    )
}

fn cmd_list() -> String {
    let mut out = String::new();
    out.push_str("Components (`uicraft add <name>`):\n");
    for c in COMPONENTS {
        out.push_str(&format!(
            "  {:<13} [{:<14}]  {}\n",
            c.name, c.primitive, c.summary
        ));
    }
    out.push_str("\nThemes (`uicraft theme <name>`):\n");
    for t in THEMES {
        out.push_str(&format!("  {:<15} {}\n", t.name, t.summary));
    }
    out
}

fn cmd_new(args: &[String]) -> Result<String, String> {
    let mut name: Option<String> = None;
    let mut parent_dir = PathBuf::from(".");
    let mut uicraft_path: Option<String> = None;
    let mut theme_name = "geist-dark".to_string();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--dir" | "--path" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "Missing value after `--dir`".to_string())?;
                parent_dir = PathBuf::from(val);
            }
            "--uicraft-path" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "Missing value after `--uicraft-path`".to_string())?;
                uicraft_path = Some(val.clone());
            }
            "--theme" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "Missing value after `--theme`".to_string())?;
                theme_name = val.clone();
            }
            flag if flag.starts_with('-') => {
                return Err(format!("Unknown option `{flag}` for `uicraft new`"));
            }
            pos => {
                if name.is_some() {
                    return Err(format!("Unexpected extra argument `{pos}`"));
                }
                name = Some(pos.to_string());
            }
        }
        i += 1;
    }

    let app_name = name.ok_or_else(|| "Usage: uicraft new <app-name>".to_string())?;
    validate_crate_name(&app_name)?;

    let theme = find_theme(&theme_name).ok_or_else(|| {
        format!("Unknown theme `{theme_name}`. Run `uicraft list` to see available themes.")
    })?;

    let project_dir = parent_dir.join(&app_name);
    if project_dir.exists() && fs::read_dir(&project_dir).is_ok_and(|mut d| d.next().is_some()) {
        return Err(format!(
            "Target directory `{}` already exists and is not empty.",
            project_dir.display()
        ));
    }

    let dep_line = match uicraft_path {
        Some(p) => format!("uicraft = {{ path = \"{}\" }}", escape_toml_path(&p)),
        None => format!(
            "uicraft = {{ git = \"https://github.com/Nghiathan13/uicraft\", tag = \"v{}\" }}",
            env!("CARGO_PKG_VERSION")
        ),
    };

    fs::create_dir_all(project_dir.join("src/ui")).map_err(|e| format!("create src/ui: {e}"))?;
    fs::create_dir_all(project_dir.join("styles")).map_err(|e| format!("create styles: {e}"))?;

    let cargo_toml = format!(
        "[package]\nname = \"{app_name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\n{dep_line}\n"
    );
    fs::write(project_dir.join("Cargo.toml"), cargo_toml)
        .map_err(|e| format!("write Cargo.toml: {e}"))?;
    fs::write(project_dir.join("styles/theme.toml"), theme.toml)
        .map_err(|e| format!("write styles/theme.toml: {e}"))?;
    write_theme_presets(&project_dir, &project_dir.join("src/ui"))?;
    fs::write(project_dir.join("SKILL.md"), SKILL_MD_SOURCE)
        .map_err(|e| format!("write SKILL.md: {e}"))?;
    fs::write(project_dir.join("src/ui/tokens.rs"), TOKENS_SOURCE)
        .map_err(|e| format!("write src/ui/tokens.rs: {e}"))?;
    fs::write(project_dir.join("src/ui/icons.rs"), ICONS_SOURCE)
        .map_err(|e| format!("write src/ui/icons.rs: {e}"))?;

    let button = find_component("button").expect("button recipe must exist");
    fs::write(project_dir.join("src/ui/button.rs"), button.source)
        .map_err(|e| format!("write src/ui/button.rs: {e}"))?;

    let ui_mod = "//! Owned UI components installed by `uicraft add`.\n#![allow(dead_code)]\n\npub mod button;\npub mod icons;\npub mod themes;\npub mod tokens;\n";
    fs::write(project_dir.join("src/ui/mod.rs"), ui_mod)
        .map_err(|e| format!("write src/ui/mod.rs: {e}"))?;

    fs::write(project_dir.join("src/main.rs"), starter_main_rs(&app_name))
        .map_err(|e| format!("write src/main.rs: {e}"))?;

    Ok(format!(
        "Created UICraft app `{app_name}` at {}\n  - Theme: {} (styles/theme.toml — live hot-reload enabled)\n  - Starter components: src/ui/tokens.rs, src/ui/button.rs\n  - AI Agent Skill: SKILL.md\n\nNext steps:\n  cd {}\n  uicraft add input dialog code-editor\n  cargo run\n",
        project_dir.display(),
        theme.name,
        project_dir.display()
    ))
}

fn cmd_add(args: &[String]) -> Result<String, String> {
    let mut project_dir = PathBuf::from(".");
    let mut force = false;
    let mut add_all = false;
    let mut requested: Vec<String> = Vec::new();

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--dir" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "Missing value after `--dir`".to_string())?;
                project_dir = PathBuf::from(val);
            }
            "--force" | "-f" => force = true,
            "--all" => add_all = true,
            flag if flag.starts_with('-') => {
                return Err(format!("Unknown option `{flag}` for `uicraft add`"));
            }
            name => requested.push(name.to_string()),
        }
        i += 1;
    }

    let recipes = if add_all {
        COMPONENTS.iter().collect::<Vec<_>>()
    } else {
        if requested.is_empty() {
            return Err(
                "Usage: uicraft add <component...> [--all] [--dir <path>] [--force]".to_string(),
            );
        }
        let mut resolved = Vec::with_capacity(requested.len());
        for q in &requested {
            let recipe = find_component(q).ok_or_else(|| {
                format!("Unknown component `{q}`. Run `uicraft list` to see available components.")
            })?;
            resolved.push(recipe);
        }
        resolved
    };

    let ui_dir = project_dir.join("src/ui");
    fs::create_dir_all(&ui_dir).map_err(|e| format!("create src/ui: {e}"))?;

    let mut report = String::new();

    let icons_path = ui_dir.join("icons.rs");
    if !icons_path.exists() {
        fs::write(&icons_path, ICONS_SOURCE).map_err(|e| format!("write icons.rs: {e}"))?;
        report.push_str("  + src/ui/icons.rs (foundation)\n");
    }
    let tokens_path = ui_dir.join("tokens.rs");
    if !tokens_path.exists() {
        fs::write(&tokens_path, TOKENS_SOURCE).map_err(|e| format!("write tokens.rs: {e}"))?;
        report.push_str("  + src/ui/tokens.rs (foundation)\n");
    }
    let theme_path = project_dir.join("styles/theme.toml");
    if !theme_path.exists() {
        fs::create_dir_all(project_dir.join("styles"))
            .map_err(|e| format!("create styles: {e}"))?;
        let dark = find_theme("geist-dark").expect("geist-dark theme");
        fs::write(&theme_path, dark.toml).map_err(|e| format!("write theme.toml: {e}"))?;
        report.push_str("  + styles/theme.toml (geist-dark)\n");
    }
    for line in write_theme_presets(&project_dir, &ui_dir)? {
        report.push_str(&line);
        report.push('\n');
    }

    let mut installed_mods = vec![
        "icons".to_string(),
        "themes".to_string(),
        "tokens".to_string(),
    ];
    for recipe in recipes {
        let dest = ui_dir.join(format!("{}.rs", recipe.module));
        installed_mods.push(recipe.module.to_string());
        if dest.exists() && !force {
            report.push_str(&format!(
                "  ~ src/ui/{}.rs (already exists; pass --force to overwrite)\n",
                recipe.module
            ));
            continue;
        }
        fs::write(&dest, recipe.source).map_err(|e| format!("write {}: {e}", dest.display()))?;
        report.push_str(&format!(
            "  + src/ui/{}.rs ({})\n",
            recipe.module, recipe.primitive
        ));
    }

    sync_ui_mod_rs(&ui_dir.join("mod.rs"), &installed_mods)?;
    Ok(format!("Updated {}:\n{report}", ui_dir.display()))
}

/// Write the two registry theme presets + the zero-I/O `src/ui/themes.rs` bridge
/// (`include_str!`) so the starter app can switch `System / Light / Dark` at runtime.
fn write_theme_presets(project_dir: &Path, ui_dir: &Path) -> Result<Vec<String>, String> {
    let mut report = Vec::new();
    let styles_dir = project_dir.join("styles");
    fs::create_dir_all(&styles_dir).map_err(|e| format!("create styles: {e}"))?;

    for preset in THEMES {
        let file = format!("{}.toml", preset.name.replace('-', "_"));
        let dest = styles_dir.join(&file);
        if dest.exists() {
            continue;
        }
        fs::write(&dest, preset.toml).map_err(|e| format!("write styles/{file}: {e}"))?;
        report.push(format!("  + styles/{file} ({})", preset.name));
    }

    let themes_path = ui_dir.join("themes.rs");
    if !themes_path.exists() {
        let src = "//! Embedded registry theme presets (0 I/O) for the `System / Light / Dark` toggle.\n\
                   //! Installed by `uicraft new`; edit the TOML files in `styles/` instead.\n\n\
                   pub const GEIST_DARK: &str = include_str!(\"../../styles/geist_dark.toml\");\n\
                   pub const GEIST_LIGHT: &str = include_str!(\"../../styles/geist_light.toml\");\n";
        fs::write(&themes_path, src).map_err(|e| format!("write src/ui/themes.rs: {e}"))?;
        report.push("  + src/ui/themes.rs (embedded theme presets)".to_string());
    }

    Ok(report)
}

fn cmd_theme(args: &[String]) -> Result<String, String> {
    let mut project_dir = PathBuf::from(".");
    let mut out_rel = PathBuf::from("styles/theme.toml");
    let mut preset_name: Option<String> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--dir" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "Missing value after `--dir`".to_string())?;
                project_dir = PathBuf::from(val);
            }
            "--out" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "Missing value after `--out`".to_string())?;
                out_rel = PathBuf::from(val);
            }
            flag if flag.starts_with('-') => {
                return Err(format!("Unknown option `{flag}` for `uicraft theme`"));
            }
            pos => {
                if preset_name.is_some() {
                    return Err(format!("Unexpected extra argument `{pos}`"));
                }
                preset_name = Some(pos.to_string());
            }
        }
        i += 1;
    }

    let name =
        preset_name.ok_or_else(|| "Usage: uicraft theme <geist-dark|geist-light>".to_string())?;
    let preset = find_theme(&name)
        .ok_or_else(|| format!("Unknown theme `{name}`. Run `uicraft list` to see themes."))?;

    let dest = project_dir.join(&out_rel);
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create theme dir: {e}"))?;
    }
    fs::write(&dest, preset.toml).map_err(|e| format!("write {}: {e}", dest.display()))?;

    Ok(format!(
        "Applied theme `{}` -> {}\n",
        preset.name,
        dest.display()
    ))
}

fn cmd_doctor(args: &[String]) -> Result<String, String> {
    let mut project_dir = PathBuf::from(".");
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--dir" => {
                i += 1;
                let val = args
                    .get(i)
                    .ok_or_else(|| "Missing value after `--dir`".to_string())?;
                project_dir = PathBuf::from(val);
            }
            flag => return Err(format!("Unknown option `{flag}` for `uicraft doctor`")),
        }
        i += 1;
    }

    let checks = [
        ("Cargo.toml", project_dir.join("Cargo.toml").is_file()),
        ("src/main.rs", project_dir.join("src/main.rs").is_file()),
        ("src/ui/mod.rs", project_dir.join("src/ui/mod.rs").is_file()),
        (
            "src/ui/tokens.rs",
            project_dir.join("src/ui/tokens.rs").is_file(),
        ),
        (
            "styles/theme.toml",
            project_dir.join("styles/theme.toml").is_file(),
        ),
        ("SKILL.md", project_dir.join("SKILL.md").is_file()),
    ];

    let mut out = format!("UICraft Doctor ({}):\n", project_dir.display());
    let mut missing = 0usize;
    for (label, ok) in checks {
        if ok {
            out.push_str(&format!("  [ok]   {label}\n"));
        } else {
            missing += 1;
            out.push_str(&format!("  [miss] {label}\n"));
        }
    }

    if let Ok(theme_src) = fs::read_to_string(project_dir.join("styles/theme.toml")) {
        let has_tokens = theme_src.contains("[tokens]");
        out.push_str(&format!(
            "  [{}] styles/theme.toml contains [tokens] table\n",
            if has_tokens { "ok" } else { "warn" }
        ));
    }

    if missing == 0 {
        out.push_str("All checks passed.\n");
    } else {
        out.push_str(&format!("{missing} item(s) missing.\n"));
    }
    Ok(out)
}

fn sync_ui_mod_rs(mod_path: &Path, modules: &[String]) -> Result<(), String> {
    let existing = fs::read_to_string(mod_path).unwrap_or_else(|_| {
        "//! Owned UI components installed by `uicraft add`.\n#![allow(dead_code)]\n\n".to_string()
    });
    let mut lines: Vec<String> = existing.lines().map(String::from).collect();
    if !lines.iter().any(|l| l.trim() == "#![allow(dead_code)]") {
        let insert_idx = lines
            .iter()
            .take_while(|l| l.trim_start().starts_with("//!"))
            .count();
        lines.insert(insert_idx, "#![allow(dead_code)]".to_string());
    }
    for m in modules {
        let decl = format!("pub mod {m};");
        if !lines.iter().any(|l| l.trim() == decl) {
            lines.push(decl);
        }
    }
    let mut content = lines.join("\n");
    if !content.ends_with('\n') {
        content.push('\n');
    }
    fs::write(mod_path, content).map_err(|e| format!("write {}: {e}", mod_path.display()))
}

fn validate_crate_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("App name cannot be empty.".to_string());
    }
    let first = name.chars().next().unwrap();
    if !first.is_ascii_alphabetic() {
        return Err(format!(
            "Invalid app name `{name}`: must start with an ASCII letter."
        ));
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(format!(
            "Invalid app name `{name}`: only ASCII letters, digits, `-`, and `_` are allowed."
        ));
    }
    Ok(())
}

fn escape_toml_path(path: &str) -> String {
    path.replace('\\', "/")
}

fn starter_main_rs(app_name: &str) -> String {
    let template = r####"mod ui;

use uicraft::prelude::*;

use crate::ui::button::button_part;
use crate::ui::themes;
use crate::ui::tokens::{GeistTokens, ThemeMode, ThemeRole};

const ID_ROOT: NodeId = NodeId(0);
const ID_TITLE: NodeId = NodeId(10);
const ID_COUNT: NodeId = NodeId(11);
const ID_ROW: NodeId = NodeId(12);
const ID_DEC: NodeId = NodeId(13);
const ID_INC: NodeId = NodeId(14);
const ID_THEME: NodeId = NodeId(15);
const TIMER_HOT_RELOAD: TimerId = TimerId(900);

struct StarterApp {
    tree: UnstyledTree,
    selectable_text: SelectableText,
    reloader: StyleHotReloader,
    tokens: GeistTokens,
    theme_mode: ThemeMode,
    scheme: ColorScheme,
    dec: Button,
    inc: Button,
    count: i64,
    focused: Option<NodeId>,
    hovered: Option<NodeId>,
    viewport: Size,
}

impl StarterApp {
    fn new() -> Self {
        let reloader = StyleHotReloader::new("styles/theme.toml")
            .expect("styles/theme.toml (created by `uicraft new`)");
        let tokens = GeistTokens::from_sheet(reloader.sheet());
        Self {
            tree: UnstyledTree::new(ID_ROOT, "__APP_NAME__"),
            selectable_text: SelectableText::new(if cfg!(target_os = "macos") {
                PlatformProfile::MacOs
            } else {
                PlatformProfile::WindowsLinux
            }),
            reloader,
            tokens,
            theme_mode: ThemeMode::System,
            scheme: ColorScheme::NoPreference,
            dec: Button::new(ID_DEC),
            inc: Button::new(ID_INC),
            count: 0,
            focused: None,
            hovered: None,
            viewport: Size {
                width: 640.0,
                height: 400.0,
            },
        }
    }
}

impl StarterApp {
    /// Load the registry preset for the active `ThemeMode` (`System` follows the OS scheme).
    fn apply_theme(&mut self, scheme: ColorScheme) {
        self.scheme = scheme;
        let src = match self.theme_mode.preset_name(scheme) {
            "geist-light" => themes::GEIST_LIGHT,
            _ => themes::GEIST_DARK,
        };
        if let Ok(sheet) = StyleSheet::from_toml(src) {
            self.reloader.switch_sheet(sheet);
            self.tokens = GeistTokens::from_sheet(self.reloader.sheet());
        }
    }

    /// Cycle `System -> Light -> Dark -> System` (the Lucide theme button).
    fn cycle_theme(&mut self) {
        self.theme_mode = self.theme_mode.next();
        self.apply_theme(self.scheme);
    }
}

impl App for StarterApp {
    fn on_init(&mut self, cx: &mut RuntimeCx) {
        let scheme = cx.preferences().color_scheme;
        self.apply_theme(scheme);
        cx.request_redraw();
        cx.apply_effects(&[Effect::ScheduleTimer {
            id: TIMER_HOT_RELOAD,
            delay_ms: 400,
        }]);
    }

    fn on_event(&mut self, event: InputEvent, cx: &mut RuntimeCx) {
        if let InputEvent::PointerMoved { target, .. } = event {
            self.hovered = target;
        }
        if let InputEvent::PreferencesChanged(prefs) = &event {
            if self.theme_mode == ThemeMode::System && prefs.color_scheme != self.scheme {
                self.apply_theme(prefs.color_scheme);
                cx.request_redraw();
            } else {
                self.scheme = prefs.color_scheme;
            }
            return;
        }
        if let InputEvent::TimerFired(TIMER_HOT_RELOAD) = event {
            if self.reloader.poll_reload().unwrap_or(false) {
                self.tokens = GeistTokens::from_sheet(self.reloader.sheet());
                cx.request_redraw();
            }
            cx.apply_effects(&[Effect::ScheduleTimer {
                id: TIMER_HOT_RELOAD,
                delay_ms: 400,
            }]);
            return;
        }

        if let InputEvent::PointerDown {
            target: Some(ID_THEME),
            button: PointerButton::Primary,
            ..
        }
        | InputEvent::SemanticAction {
            target: ID_THEME,
            action: SemanticAction::Click,
        } = &event
        {
            cx.apply_effects(&self.selectable_text.sync_focus(None));
            self.cycle_theme();
            cx.request_redraw();
            return;
        }

        let vis = self.tree.on_input_event(&event);
        cx.apply_effects(&vis);
        let (handled, mut eff) = self.selectable_text.handle_static_event(&event, &self.tree, cx.now());
        if handled {
            cx.apply_effects(&eff);
            return;
        }
        eff.extend(self.dec.handle_event(&event));
        eff.extend(self.inc.handle_event(&event));
        for e in &eff {
            match *e {
                Effect::SetFocus(id) => self.focused = Some(id),
                Effect::ClearFocus => self.focused = None,
                Effect::Activated(id) if id == ID_DEC => self.count -= 1,
                Effect::Activated(id) if id == ID_INC => self.count += 1,
                _ => {}
            }
        }
        cx.apply_effects(&eff);
    }

    fn layout(&mut self, viewport: Size) {
        self.viewport = viewport;
        let root = taffy::Style {
            flex_direction: taffy::FlexDirection::Column,
            padding: taffy::Rect::length(32.0),
            gap: taffy::Size {
                width: taffy::LengthPercentage::length(16.0),
                height: taffy::LengthPercentage::length(16.0),
            },
            size: taffy::Size {
                width: taffy::Dimension::length(viewport.width as f32),
                height: taffy::Dimension::length(viewport.height as f32),
            },
            ..Default::default()
        };
        self.tree.begin_frame(root, self.focused);
        self.tree.set_static_text_selection_color(self.tokens.text_selection_color());

        self.tree.add_part(
            None,
            PartSpec::new(ID_TITLE)
                .layout(taffy::Style {
                    size: taffy::Size {
                        width: taffy::Dimension::length(420.0),
                        height: taffy::Dimension::length(36.0),
                    },
                    ..Default::default()
                })
                .semantics(SemanticsNode::new(ID_TITLE, Role::Heading, "__APP_NAME__").with_level(1))
                .text("__APP_NAME__ — UICraft + Live Hot-Reload")
                .style(Style::new().base(BoxStyle::new()
                    .text(22.0, false, GeistTokens::rgb(self.tokens.fg))
                    .font_weight(700)
                    .text_align(TextAlign::Left))),
        );

        self.tree.add_part(
            None,
            PartSpec::new(ID_COUNT)
                .layout(taffy::Style {
                    size: taffy::Size {
                        width: taffy::Dimension::length(380.0),
                        height: taffy::Dimension::length(28.0),
                    },
                    ..Default::default()
                })
                .text(format!(
                    "Count: {}  (edit styles/theme.toml for instant hot-reload)",
                    self.count
                ))
                .style(Style::new().base(BoxStyle::new().text(
                    14.0,
                    false,
                    GeistTokens::rgb(self.tokens.fg_muted),
                ))),
        );

        self.tree.add_part(
            None,
            PartSpec::new(ID_ROW).layout(taffy::Style {
                flex_direction: taffy::FlexDirection::Row,
                gap: taffy::Size {
                    width: taffy::LengthPercentage::length(12.0),
                    height: taffy::LengthPercentage::length(12.0),
                },
                ..Default::default()
            }),
        );

        let btn_layout = self.tokens.control_layout(120.0);

        self.tree.add_part(
            Some(ID_ROW),
            button_part(&self.dec, "Decrement", btn_layout.clone(), &self.tokens),
        );
        self.tree.add_part(
            Some(ID_ROW),
            button_part(&self.inc, "Increment", btn_layout, &self.tokens),
        );

        // Lucide theme toggle: System (theo OS, mặc định) -> Light -> Dark.
        let mode_label = self.theme_mode.label();
        let theme_icon = SvgIcon::parse(self.theme_mode.icon()).ok();
        let icon_color = self.tokens.fg;
        let label_style = self.tokens.control_text(self.tokens.fg);
        self.tree.add_part(
            Some(ID_ROW),
            PartSpec::new(ID_THEME)
                .layout(self.tokens.control_layout(150.0))
                .interactive(true)
                .semantics(SemanticsNode::new(
                    ID_THEME,
                    Role::Button,
                    format!("Theme: {mode_label}"),
                ))
                .style(self.tokens.themed("button", ThemeRole::Control))
                .render_slot(move |cx, rect, _| {
                    if let Some(icon) = &theme_icon {
                        cx.draw_svg(
                            Rect {
                                x: rect.x + 10.0,
                                y: rect.y + ((rect.height - 16.0) * 0.5).round(),
                                width: 16.0,
                                height: 16.0,
                            },
                            icon.clone(),
                            icon_color,
                        );
                    }
                    cx.draw_text_left(
                        Rect {
                            x: rect.x + 34.0,
                            y: rect.y,
                            width: rect.width - 42.0,
                            height: rect.height,
                        },
                        mode_label,
                        label_style,
                    );
                }),
        );

        self.tree.compute_layout(viewport);
    }

    fn layout_window_with_text(
        &mut self,
        window: WindowId,
        viewport: Size,
        scale: f32,
        text_engine: &mut TextEngine,
    ) {
        if window.is_primary() {
            self.layout(viewport);
            self.selectable_text.update_parts(&mut self.tree);
            self.tree.prepare_text_parts(text_engine, scale);
        }
    }

    fn hit_test(&self, point: Point) -> Option<NodeId> {
        self.tree.hit_test(point)
    }

    fn hit_test_wheel(&self, window_id: WindowId, point: Point) -> Option<NodeId> {
        if window_id.is_primary() { self.tree.hit_test_wheel(point) } else { None }
    }

    fn cursor_for(&self, hovered: Option<NodeId>, _captured: bool) -> CursorIcon {
        self.tree.cursor_for(hovered)
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        cx.fill_rounded_rect(
            Rect {
                x: 0.0,
                y: 0.0,
                width: self.viewport.width,
                height: self.viewport.height,
            },
            0.0,
            self.tokens.canvas,
        );
        self.tree.paint(cx, self.hovered);
    }

    fn semantics(&self) -> Option<SemanticsTree> {
        Some(self.tree.semantics_tree())
    }
}

fn main() {
    uicraft::run(
        WindowConfig::new("__APP_NAME__", 640.0, 400.0).with_min_size(420.0, 280.0),
        StarterApp::new(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starter_app_passes_wai_aria_audit_and_button_click() {
        let mut harness = TestHarness::new(
            StarterApp::new(),
            Size {
                width: 640.0,
                height: 400.0,
            },
        );
        let tree = harness.semantics().expect("semantics");
        assert!(audit_semantics_tree(&tree).is_empty());

        harness.click_node(ID_INC);
        assert_eq!(harness.app().count, 1);
        harness.click_node(ID_DEC);
        assert_eq!(harness.app().count, 0);

        // Registry theme toggle: System -> Light -> Dark -> System.
        assert_eq!(harness.app().theme_mode, ThemeMode::System);
        harness.click_node(ID_THEME);
        assert_eq!(harness.app().theme_mode, ThemeMode::Light);
        assert_eq!(harness.app().reloader.sheet().name(), Some("Geist Light"));
        harness.click_node(ID_THEME);
        assert_eq!(harness.app().theme_mode, ThemeMode::Dark);
        assert_eq!(harness.app().reloader.sheet().name(), Some("Geist Dark"));
        harness.click_node(ID_THEME);
        assert_eq!(harness.app().theme_mode, ThemeMode::System);
    }

    #[test]
    fn every_component_style_is_driven_by_the_theme_roles() {
        // Editing `[parts.button]` restyles 100% of the Control-role components, and
        // `[parts.<component>]` wins over the role it belongs to.
        let sheet = StyleSheet::from_toml(
            r##"
[tokens]
surface = "#101010"
[parts.button.base]
bg = "#ff0000"
[parts.accordion.base]
bg = "#00ff00"
"##,
        )
        .expect("theme sheet");
        let tokens = GeistTokens::from_sheet(&sheet);
        let resolved = |component: &str, role: ThemeRole| {
            tokens
                .themed(component, role)
                .resolve(&PartState::default())
                .background
        };
        assert_eq!(
            resolved("button", ThemeRole::Control),
            Some(Background::Solid(Color::from_rgb8(255, 0, 0)))
        );
        assert_eq!(
            resolved("accordion", ThemeRole::Control),
            Some(Background::Solid(Color::from_rgb8(0, 255, 0)))
        );
        assert_eq!(
            resolved("tabs", ThemeRole::Control),
            Some(Background::Solid(Color::from_rgb8(255, 0, 0)))
        );

        // Bespoke recipes keep their own look unless the theme opts in per component.
        let fallback = Style::new().base(BoxStyle::new().bg(Color::from_rgb8(1, 2, 3)));
        assert_eq!(
            tokens
                .themed_only("badge", fallback.clone())
                .resolve(&PartState::default())
                .background,
            Some(Background::Solid(Color::from_rgb8(1, 2, 3)))
        );
        let with_badge = StyleSheet::from_toml("[parts.badge.base]\nbg = \"#0a0b0c\"\n")
            .expect("badge override sheet");
        assert_eq!(
            GeistTokens::from_sheet(&with_badge)
                .themed_only("badge", fallback)
                .resolve(&PartState::default())
                .background,
            Some(Background::Solid(Color::from_rgb8(10, 11, 12)))
        );
    }
}
"####;
    template.replace("__APP_NAME__", app_name)
}
