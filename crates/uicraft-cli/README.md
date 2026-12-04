# `uicraft-cli`

Zero-dependency CLI & Vercel/`shadcn`-style copy-paste component registry for **UICraft**.

`uicraft add` copies the same Geist recipes that Studio renders from [`uicraft-components`](../uicraft-components/).

Core UICraft crates remain **100% unstyled headless**; `uicraft add` copies clean, editable Geist-styled Rust component recipes directly into your project's `src/ui/` folder so you own every line and pixel.

## Commands

```bash
# Scaffold a new UICraft app with live TOML hot-reload + SKILL.md
cargo run -p uicraft-cli -- new my-app --uicraft-path /path/to/uicraft/crates/uicraft

# List all 75 component recipes & 2 theme presets
cargo run -p uicraft-cli -- list

# Copy recipes into src/ui/ (never overwrites unless --force)
cargo run -p uicraft-cli -- add button input switch dialog code-editor
cargo run -p uicraft-cli -- add --all

# Switch live hot-reloadable theme preset
cargo run -p uicraft-cli -- theme geist-light

# Validate project files
cargo run -p uicraft-cli -- doctor
```
