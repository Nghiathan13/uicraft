//! Embedded offline Geist component & theme registry (0 runtime dependencies).

/// Descriptor for a copy-paste styled component recipe in `registry/components/`.
#[derive(Debug, Clone, Copy)]
pub struct ComponentRecipe {
    /// CLI name (kebab-case), e.g. `"code-editor"`.
    pub name: &'static str,
    /// Rust module / file stem (snake_case), e.g. `"code_editor"`.
    pub module: &'static str,
    /// Underlying headless primitive(s) wrapped.
    pub primitive: &'static str,
    /// Short human-readable summary.
    pub summary: &'static str,
    /// Full Rust source file copied into `src/ui/<module>.rs`.
    pub source: &'static str,
}

/// Descriptor for a live hot-reloadable TOML theme preset in `registry/themes/`.
#[derive(Debug, Clone, Copy)]
pub struct ThemePreset {
    pub name: &'static str,
    pub summary: &'static str,
    pub toml: &'static str,
}

pub const TOKENS_SOURCE: &str = include_str!("../../../registry/tokens.rs");
pub const SKILL_MD_SOURCE: &str = include_str!("../../../docs/SKILL.md");

pub const THEMES: &[ThemePreset] = &[
    ThemePreset {
        name: "geist-dark",
        summary: "Vercel-inspired monochrome dark theme (#09090b canvas, crisp hairline borders)",
        toml: include_str!("../../../registry/themes/geist_dark.toml"),
    },
    ThemePreset {
        name: "geist-light",
        summary: "Vercel-inspired crisp monochrome light theme (#ffffff canvas)",
        toml: include_str!("../../../registry/themes/geist_light.toml"),
    },
    ThemePreset {
        name: "high-contrast",
        summary: "WCAG 2.2 AAA high-contrast dark theme (>= 7:1 contrast)",
        toml: include_str!("../../../registry/themes/high_contrast.toml"),
    },
];

pub const COMPONENTS: &[ComponentRecipe] = &[
    ComponentRecipe {
        name: "button",
        module: "button",
        primitive: "Button",
        summary: "Primary, Secondary, Ghost & Destructive button styles + Auto-Semantics",
        source: include_str!("../../../registry/components/button.rs"),
    },
    ComponentRecipe {
        name: "input",
        module: "input",
        primitive: "TextInput",
        summary: "Text input with focus ring, placeholder, IME & invalid state",
        source: include_str!("../../../registry/components/input.rs"),
    },
    ComponentRecipe {
        name: "switch",
        module: "switch",
        primitive: "Switch",
        summary: "Accessible toggle switch with CHECKED & FOCUS_VISIBLE styling",
        source: include_str!("../../../registry/components/switch.rs"),
    },
    ComponentRecipe {
        name: "badge",
        module: "badge",
        primitive: "PartSpec",
        summary: "Compact status pill (Neutral, Accent, Success, Warning, Danger)",
        source: include_str!("../../../registry/components/badge.rs"),
    },
    ComponentRecipe {
        name: "card",
        module: "card",
        primitive: "PartSpec",
        summary: "Hairline bordered Geist surface container",
        source: include_str!("../../../registry/components/card.rs"),
    },
    ComponentRecipe {
        name: "dialog",
        module: "dialog",
        primitive: "Dialog",
        summary: "Centered modal overlay with backdrop + FocusTrap Cancel/Confirm buttons",
        source: include_str!("../../../registry/components/dialog.rs"),
    },
    ComponentRecipe {
        name: "tabs",
        module: "tabs",
        primitive: "Tabs",
        summary: "Segmented tab bar triggers with SELECTED & FOCUS_VISIBLE states",
        source: include_str!("../../../registry/components/tabs.rs"),
    },
    ComponentRecipe {
        name: "select",
        module: "select",
        primitive: "Select",
        summary: "Select trigger and floating menu option styles",
        source: include_str!("../../../registry/components/select.rs"),
    },
    ComponentRecipe {
        name: "command",
        module: "command",
        primitive: "CommandPalette",
        summary: "Cmd+K spotlight search overlay and highlighted row styles",
        source: include_str!("../../../registry/components/command.rs"),
    },
    ComponentRecipe {
        name: "code-editor",
        module: "code_editor",
        primitive: "CodeEditor",
        summary: "Virtualized Rope CodeEditor with RustSyntaxHighlighter & Geist palette",
        source: include_str!("../../../registry/components/code_editor.rs"),
    },
];

pub fn find_component(query: &str) -> Option<&'static ComponentRecipe> {
    let normalized = query.trim().to_ascii_lowercase().replace('_', "-");
    COMPONENTS
        .iter()
        .find(|c| c.name == normalized || c.module == query.trim().to_ascii_lowercase())
}

pub fn find_theme(query: &str) -> Option<&'static ThemePreset> {
    let normalized = query.trim().to_ascii_lowercase().replace('_', "-");
    THEMES.iter().find(|t| t.name == normalized)
}
