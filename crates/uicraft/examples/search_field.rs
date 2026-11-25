//! Declarative Composable Primitive (`define_primitive!` + `PartsConfig` + `mount_primitive`)
//! — Native Rust counterpart of `vercel-labs/ui`'s `SearchField` (`definePrimitive` + `createParts`).
//!
//! Run: `cargo run -p uicraft --example search_field`

use uicraft::prelude::*;

define_primitive! {
    /// Custom `SearchField` composed from `TextInput` + conditional `Button` + `FocusRecovery`.
    pub struct SearchField {
        name: "search-field",
        slots: [root_id, input_id, clear_id],
        fields: {
            input: TextInput,
            clear_btn: Button,
            recovery: FocusRecovery,
        },
        new(base_id: NodeId, platform: PlatformProfile) {
            let ids = SlotIds::new(base_id);
            let input_id = ids.slot(1);
            let clear_id = ids.slot(2);
            let mut input = TextInput::single_line(input_id, "", platform)
                .with_blink_timer(TimerId(1), 530);
            let _ = input.set_focused(true);
            Self {
                ids,
                input,
                clear_btn: Button::new(clear_id),
                recovery: FocusRecovery::new(),
            }
        },
        on_event(self, event, now) {
            let mut eff = self.input.handle_event(event, now);
            let has_text = !self.input.text().is_empty();
            if has_text {
                eff.extend(self.clear_btn.handle_event(event));
            }

            let clear_id = self.clear_id();
            if eff.iter().any(|e| matches!(e, Effect::Activated(id) if *id == clear_id)) {
                self.recovery.capture(Some(self.input_id()));
                let clear_ev = InputEvent::SemanticAction {
                    target: self.input_id(),
                    action: SemanticAction::SetText(String::new()),
                };
                eff.extend(self.input.handle_event(&clear_ev, now));
                eff.extend(self.recovery.restore());
                let _ = self.input.set_focused(true);
            }
            eff
        },
        slots_spec(self) {
            let has_text = !self.input.text().is_empty();
            let display = if has_text {
                self.input.text().to_string()
            } else {
                "Search primitives, docs, or commands...".to_string()
            };
            vec![
                SlotSpec::container("root", self.root_id(), Role::Group, "Search field"),
                SlotSpec::new("input", self.input_id(), Role::SearchBox, "Search")
                    .parent("root")
                    .interactive(true)
                    .text_input(true)
                    .text(display)
                    .semantics(self.input.semantics_node("Search", Rect::default())),
                SlotSpec::new("clear", self.clear_id(), Role::Button, "Clear search")
                    .parent("root")
                    .present(has_text)
                    .interactive(true)
                    .state_flag(SlotFlags::PRESSED, self.clear_btn.is_pressed())
                    .text("×")
                    .semantics(self.clear_btn.semantics_node("Clear search", Rect::default())),
            ]
        }
    }
}

struct SearchApp {
    tree: UnstyledTree,
    search: SearchField,
    focused: Option<NodeId>,
    hovered: Option<NodeId>,
    viewport: Size,
}

impl SearchApp {
    fn new() -> Self {
        let search = SearchField::new(NodeId(100), PlatformProfile::WindowsLinux);
        let focused = Some(search.input_id());
        Self {
            tree: UnstyledTree::new(NodeId(0), "UICraft SearchField"),
            search,
            focused,
            hovered: None,
            viewport: Size {
                width: 600.0,
                height: 260.0,
            },
        }
    }
}

impl App for SearchApp {
    fn on_event(&mut self, event: InputEvent, cx: &mut RuntimeCx) {
        if let InputEvent::PointerMoved { target, .. } = event {
            self.hovered = target;
        }
        let vis = self.tree.on_input_event(&event);
        let eff = self.search.handle_event(&event, cx.now());
        for e in &eff {
            match *e {
                Effect::SetFocus(id) => {
                    self.focused = Some(id);
                    let _ = self.search.input.set_focused(id == self.search.input_id());
                }
                Effect::ClearFocus => {
                    self.focused = None;
                    let _ = self.search.input.set_focused(false);
                }
                _ => {}
            }
        }
        cx.apply_effects(&vis);
        cx.apply_effects(&eff);
    }

    fn layout(&mut self, viewport: Size) {
        self.viewport = viewport;
        let root_layout = taffy::Style {
            flex_direction: taffy::FlexDirection::Column,
            padding: taffy::Rect::length(32.0),
            size: taffy::Size {
                width: taffy::Dimension::length(viewport.width as f32),
                height: taffy::Dimension::length(viewport.height as f32),
            },
            ..Default::default()
        };
        self.tree.begin_frame(root_layout, self.focused);

        let parts = PartsConfig::new()
            .slot(
                "root",
                taffy::Style {
                    flex_direction: taffy::FlexDirection::Row,
                    gap: taffy::Size {
                        width: taffy::LengthPercentage::length(8.0),
                        height: taffy::LengthPercentage::length(8.0),
                    },
                    padding: taffy::Rect::length(8.0),
                    size: taffy::Size {
                        width: taffy::Dimension::length(460.0),
                        height: taffy::Dimension::length(56.0),
                    },
                    ..Default::default()
                },
                Style::new().base(
                    BoxStyle::new()
                        .bg(Color::from_rgb8(17, 17, 20))
                        .border(1.0, Color::from_rgb8(39, 39, 42))
                        .radius(10.0),
                ),
            )
            .slot(
                "input",
                taffy::Style {
                    flex_grow: 1.0,
                    size: taffy::Size {
                        width: taffy::Dimension::auto(),
                        height: taffy::Dimension::length(38.0),
                    },
                    ..Default::default()
                },
                Style::new()
                    .base(
                        BoxStyle::new()
                            .bg(Color::from_rgb8(24, 24, 27))
                            .border(1.0, Color::from_rgb8(63, 63, 70))
                            .radius(8.0)
                            .text(14.0, false, (250, 250, 250)),
                    )
                    .when(
                        PartStateFlags::FOCUSED,
                        BoxStyle::new().focus_ring(2.0, 2.0, Color::from_rgb8(56, 189, 248)),
                    ),
            )
            .slot(
                "clear",
                taffy::Style {
                    size: taffy::Size {
                        width: taffy::Dimension::length(38.0),
                        height: taffy::Dimension::length(38.0),
                    },
                    ..Default::default()
                },
                Style::new()
                    .base(
                        BoxStyle::new()
                            .bg(Color::from_rgb8(39, 39, 42))
                            .radius(8.0)
                            .text(16.0, true, (250, 250, 250)),
                    )
                    .when(
                        PartStateFlags::HOVER,
                        BoxStyle::new().bg(Color::from_rgb8(63, 63, 70)),
                    ),
            );

        self.tree.mount_primitive(None, &self.search, parts);
        self.tree.compute_layout(viewport);
    }

    fn hit_test(&self, point: Point) -> Option<NodeId> {
        self.tree.hit_test(point)
    }

    fn cursor_for(&self, hovered: Option<NodeId>, _captured: bool) -> CursorIcon {
        if hovered == Some(self.search.input_id()) {
            CursorIcon::Text
        } else if hovered == Some(self.search.clear_id()) {
            CursorIcon::Pointer
        } else {
            CursorIcon::Default
        }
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
            Color::from_rgb8(9, 9, 11),
        );
        self.tree.paint(cx, self.hovered);
    }

    fn semantics(&self) -> Option<SemanticsTree> {
        Some(self.tree.semantics_tree())
    }
}

fn main() {
    uicraft::run(
        WindowConfig::new("UICraft — Composable SearchField", 600.0, 260.0),
        SearchApp::new(),
    );
}
