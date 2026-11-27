//! # UICraft
//!
//! **UICraft** is an unstyled headless, AI-native, GPU/CPU exact-damage UI framework
//! for native Rust desktop applications.
//!
//! ## Architecture
//! - [`behaviors`] (`uicraft-behaviors`): 30 zero-dependency Sans-I/O atomic interaction
//!   behaviors, B-Tree `Rope`, deterministic animation (`Tween`/`Spring`), and WAI-ARIA 1.2
//!   `SemanticsTree` + linter.
//! - [`primitives`] (`uicraft-primitives`): 52 unstyled headless primitives covering
//!   29/29 WAI-ARIA APG patterns plus Reka/Ark/React Aria controls and `CodeEditor` with
//!   100% auto-semantics.
//! - [`runtime`] (`uicraft-runtime`): Dual `wgpu` GPU + `tiny-skia` CPU renderer with
//!   100.00% exact pixel damage, Rich Text & Subpixel LCD AA, `ImageAtlas`, `UnstyledTree`,
//!   live JSON/TOML `StyleHotReloader`, WCAG 2.2 contrast audit, and headless `TestHarness`.
//! - [`agent`] (`uicraft-agent`): Token-efficient AI agent bridge (`snapshot`, `query`, `act`)
//!   with safety guardrails (`secret`, `off_limits`, `confirm`), MCP stdio server, and CLI.
//!
//! ## Quick Start
//! ```rust,no_run
//! use uicraft::prelude::*;
//!
//! struct HelloApp {
//!     tree: UnstyledTree,
//!     hovered: Option<NodeId>,
//! }
//!
//! impl App for HelloApp {
//!     fn on_event(&mut self, event: InputEvent, cx: &mut RuntimeCx) {
//!         if let InputEvent::PointerMoved { target, .. } = event {
//!             self.hovered = target;
//!         }
//!         let effects = self.tree.on_input_event(&event);
//!         cx.apply_effects(&effects);
//!     }
//!
//!     fn layout(&mut self, viewport: Size) {
//!         let root = taffy::Style {
//!             flex_direction: taffy::FlexDirection::Column,
//!             padding: taffy::Rect::length(32.0),
//!             size: taffy::Size {
//!                 width: taffy::Dimension::length(viewport.width as f32),
//!                 height: taffy::Dimension::length(viewport.height as f32),
//!             },
//!             ..Default::default()
//!         };
//!         self.tree.begin_frame(root, None);
//!         self.tree.add_part(
//!             None,
//!             PartSpec::new(NodeId(1))
//!                 .layout(taffy::Style {
//!                     size: taffy::Size {
//!                         width: taffy::Dimension::length(220.0),
//!                         height: taffy::Dimension::length(48.0),
//!                     },
//!                     ..Default::default()
//!                 })
//!                 .text("Hello, UICraft!")
//!                 .style(Style::new().base(
//!                     BoxStyle::new()
//!                         .bg(Color::from_rgb8(24, 24, 27))
//!                         .border(1.0, Color::from_rgb8(63, 63, 70))
//!                         .radius(10.0)
//!                         .text(18.0, true, (250, 250, 250)),
//!                 )),
//!         );
//!         self.tree.compute_layout(viewport);
//!     }
//!
//!     fn hit_test(&self, point: Point) -> Option<NodeId> {
//!         self.tree.hit_test(point)
//!     }
//!
//!     fn paint(&mut self, cx: &mut PaintCx<'_>) {
//!         self.tree.paint(cx, self.hovered);
//!     }
//! }
//!
//! fn main() {
//!     uicraft::run(
//!         WindowConfig::new("Hello UICraft", 640.0, 400.0),
//!         HelloApp {
//!             tree: UnstyledTree::new(NodeId(0), "Hello UICraft"),
//!             hovered: None,
//!         },
//!     );
//! }
//! ```

pub use uicraft_behaviors as behaviors;

#[cfg(feature = "primitives")]
pub use uicraft_primitives as primitives;

#[cfg(feature = "runtime")]
pub use uicraft_runtime as runtime;

#[cfg(feature = "agent")]
pub use uicraft_agent as agent;

#[cfg(feature = "runtime")]
pub use uicraft_runtime::{
    ActiveRenderer, App, EventProxy, RendererPreference, RuntimeCx, WindowCommand, WindowConfig,
    run, run_with_renderer, taffy,
};

/// Convenient re-exports for building applications with UICraft.
pub mod prelude {
    pub use uicraft_behaviors::{
        AgentMark, AriaViolation, AriaViolationKind, CanvasOptions, CanvasViewport, CheckedState,
        ColorScheme, ComposedPrimitive, ContrastPreference, CursorIcon, DismissReason, Easing,
        Effect, FocusRecovery, FocusVisible, InputEvent, InteractionModality, InvalidState, Key,
        KeyChord, LiveRegion, MemoryStorage, Modifiers, MotionPreference, NodeId, NumericRange,
        Orientation, PlatformProfile, Point, PointerButton, PopupAlign, PopupOptions,
        PopupPosition, PopupSide, Rect, Role, Rope, ScrollModel, SelectionMode, SemanticAction,
        SemanticsNode, SemanticsTree, ShortcutBinding, ShortcutId, ShortcutRegistry, Size,
        SlotFlags, SlotIds, SlotSpec, Spring, SpringConfig, StorageValue, TapEvent, TapGesture,
        TextBuffer, TimerId, Timestamp, Tween, UiStorage, UserPreferences,
        VariableHeightVirtualizer, VirtualItemLayout, audit_semantics_tree, compute_popup_position,
        define_primitive, ensure_caret_visible,
    };

    #[cfg(feature = "primitives")]
    pub use uicraft_primitives::*;

    #[cfg(feature = "runtime")]
    pub use uicraft_runtime::{
        ActiveRenderer, App, Background, BoxShadowSpec, BoxStyle, Color, DamageRect, DamageReport,
        DamageTracker, DecorationRect, DrawCmd, EventProxy, FileStorage, FontFamily, GlyphBitmap,
        GlyphCluster, GlyphContent, ImageData, ImageId, LineMetrics, PaintCx, PartRenderer,
        PartSpec, PartState, PartStateFlags, PartsConfig, PositionedGlyph, RendererPreference,
        RuntimeCx, Scene, ShapedLayout, SlotBinding, Style, StyleHotReloader, StyleSheet,
        StyleSheetError, SubpixelMode, TestHarness, TextAlign, TextEditPaintStyle, TextEngine,
        TextMetrics, TextOverflow, TextRun, TextStyle, TokenValue, UnstyledTree, VirtualCodeLine,
        VirtualCodePaintStyle, WcagLevel, WindowCommand, WindowConfig, contrast_ratio, meets_wcag,
        paint_text_editor, paint_virtual_code_lines, parse_color_str, relative_luminance, run,
        run_with_renderer, taffy,
    };

    #[cfg(feature = "agent")]
    pub use uicraft_agent::{
        ActOutcome, ActStep, AgentAction, AgentComponent, AgentObserver, AgentQuery, AgentRange,
        AgentSnapshot, AgentTarget, ComponentDelta, SnapshotDelta, act, diff_snapshots, query,
        snapshot, snapshot_tree,
    };
}
