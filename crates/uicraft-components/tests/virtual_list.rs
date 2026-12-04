use uicraft::prelude::*;
use uicraft_components::{
    tokens::GeistTokens,
    virtual_list::{
        VIRTUAL_LIST_SCROLLBAR_MIN_THUMB, VirtualListMetrics, VirtualListRenderConfig,
        VirtualListRowContent, mount_virtual_list, virtual_list_container_style,
        virtual_list_metrics, virtual_list_row_part, virtual_list_row_style,
    },
};

const ID_LIST: NodeId = NodeId(100);
const ID_LABEL: NodeId = NodeId(101);
const ID_SCROLLBAR: NodeId = NodeId(102);
const ROW_BASE: u64 = 10_000;
const ROW_COUNT: usize = 10_000;

fn row_id(index: usize) -> NodeId {
    NodeId(ROW_BASE + index as u64)
}

fn row_from_id(id: NodeId) -> Option<usize> {
    let idx = id.0.checked_sub(ROW_BASE)? as usize;
    (idx < ROW_COUNT).then_some(idx)
}

fn color_from_rgb((r, g, b): (u8, u8, u8)) -> Color {
    Color::from_rgb8(r, g, b)
}

struct VirtualListHarnessApp {
    list: VirtualList,
    tree: UnstyledTree,
    tokens: GeistTokens,
    bounds: Rect,
    metrics: VirtualListMetrics,
    hovered: Option<NodeId>,
    focused: Option<NodeId>,
    scrollbar_dragging: bool,
    scrollbar_grab_y: f64,
    scale_factor: f64,
}

impl VirtualListHarnessApp {
    fn new(scale_factor: f64) -> Self {
        let tokens = GeistTokens::default();
        let bounds = Rect {
            x: 16.0,
            y: 44.0,
            width: 500.0,
            height: 264.0,
        };
        let metrics = virtual_list_metrics(bounds);
        let heights: Vec<f64> = (0..ROW_COUNT)
            .map(|i| match i % 5 {
                0 => 76.0,
                1 | 3 => 54.0,
                _ => 36.0,
            })
            .collect();
        let list = VirtualList::new(
            ID_LIST,
            heights,
            Size {
                width: metrics.viewport_rect.width,
                height: metrics.viewport_rect.height,
            },
        );
        Self {
            list,
            tree: UnstyledTree::default(),
            tokens,
            bounds,
            metrics,
            hovered: None,
            focused: None,
            scrollbar_dragging: false,
            scrollbar_grab_y: 0.0,
            scale_factor,
        }
    }

    fn sync_focus(&mut self, target: Option<NodeId>) {
        self.focused = target;
        self.tree.set_focused(target);
    }
}

impl App for VirtualListHarnessApp {
    fn layout(&mut self, viewport: Size) {
        self.tree.begin_frame(Default::default(), self.focused);
        self.tree.add_overlay(
            PartSpec::new(ID_LABEL)
                .z_index(1)
                .semantics(SemanticsNode::new(ID_LABEL, Role::Label, "Runtime events")),
            Rect {
                x: self.bounds.x,
                y: 16.0,
                width: self.bounds.width,
                height: f64::from(self.tokens.line_height),
            },
        );
        self.metrics = virtual_list_metrics(self.bounds);
        self.list.set_viewport(Size {
            width: self.metrics.viewport_rect.width,
            height: self.metrics.viewport_rect.height,
        });
        let config = VirtualListRenderConfig::new("Runtime events")
            .with_labelled_by(Some(ID_LABEL))
            .with_scrollbar(Some(ID_SCROLLBAR), self.scrollbar_dragging)
            .with_scale_factor(self.scale_factor)
            .with_focused_node(self.focused);
        self.metrics = mount_virtual_list(
            &mut self.tree,
            &self.list,
            self.bounds,
            &config,
            row_id,
            |idx| {
                let h = self.list.virtualizer().height_of(idx);
                let base = VirtualListRowContent::new(format!("Event #{:05}", idx + 1))
                    .with_badge(format!("{}px", h as u32));
                if h >= 66.0 {
                    base.with_subtitle(format!(
                        "Diagnostic trace payload for worker shard #{} with stack metrics",
                        idx % 16
                    ))
                } else if h >= 46.0 {
                    base.with_subtitle(format!("Subsystem dispatch on queue #{}", idx % 8))
                } else {
                    base
                }
            },
            &self.tokens,
        );
        self.tree.compute_layout(viewport);
    }

    fn hit_test(&self, point: Point) -> Option<NodeId> {
        self.tree.hit_test(point)
    }

    fn cursor_for(&self, hovered: Option<NodeId>, _captured: bool) -> CursorIcon {
        if self.scrollbar_dragging {
            CursorIcon::Grabbing
        } else {
            self.tree.cursor_for(hovered)
        }
    }

    fn on_event(&mut self, event: InputEvent, cx: &mut RuntimeCx) {
        cx.apply_effects(&self.tree.on_input_event(&event));
        match &event {
            InputEvent::PointerMoved { target, position } => {
                self.hovered = *target;
                if self.scrollbar_dragging {
                    let track = self.metrics.scrollbar_track_rect;
                    let top = position.y - self.scrollbar_grab_y - track.y;
                    let eff = self.list.scroll_vertical_thumb_to(
                        top,
                        track.height,
                        VIRTUAL_LIST_SCROLLBAR_MIN_THUMB,
                    );
                    cx.apply_effects(&eff);
                    return;
                }
            }
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                target: Some(ID_SCROLLBAR),
                position,
            } => {
                if let Some(thumb) = self.tree.bounds_of(ID_SCROLLBAR) {
                    self.scrollbar_grab_y = position.y - thumb.y;
                    self.scrollbar_dragging = true;
                    cx.apply_effects(&[
                        Effect::CapturePointer(ID_SCROLLBAR),
                        Effect::RequestRedraw,
                    ]);
                    self.sync_focus(Some(ID_SCROLLBAR));
                    return;
                }
            }
            InputEvent::PointerUp {
                button: PointerButton::Primary,
                ..
            } if self.scrollbar_dragging => {
                self.scrollbar_dragging = false;
                cx.apply_effects(&[Effect::ReleasePointer(ID_SCROLLBAR), Effect::RequestRedraw]);
                return;
            }
            InputEvent::KeyDown {
                key: Key::Tab,
                modifiers,
                ..
            } if !modifiers.ctrl && !modifiers.alt && !modifiers.meta => {
                let next = match self.focused {
                    None => Some(ID_LIST),
                    Some(ID_LIST) => Some(ID_SCROLLBAR),
                    _ => None,
                };
                self.sync_focus(next);
                cx.request_redraw();
                return;
            }
            InputEvent::WindowFocused(false) => {
                self.scrollbar_dragging = false;
            }
            _ => {}
        }

        let eff = self.list.handle_event_with_items(&event, row_from_id);
        cx.apply_effects(&eff);
        if let Some(target) = eff.iter().rev().find_map(|e| match e {
            Effect::SetFocus(id) => Some(*id),
            _ => None,
        }) {
            self.sync_focus(Some(target));
        }
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        self.tree.paint(cx, self.hovered);
    }

    fn semantics(&self) -> Option<SemanticsTree> {
        Some(self.tree.semantics_tree())
    }
}

#[test]
fn virtual_list_styles_meet_wcag_aa_contrast_across_all_themes_and_honor_overrides() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        let container_style = virtual_list_container_style(&tokens);
        let container = container_style.resolve(&PartState::new());
        assert_eq!(container.radius, Some(tokens.radius_ctrl));
        let Some(Background::Solid(container_bg)) = container.background else {
            panic!("{theme} virtual_list container must have a solid background");
        };
        assert_eq!(container.border_color, Some(tokens.border));
        assert_eq!(container.border_width, Some(1.0));

        let container_fv = container_style
            .resolve(&PartState::new().with_flag(PartStateFlags::FOCUS_VISIBLE, true));
        let container_ring = container_fv
            .focus_ring_color
            .expect("container focus ring color");
        assert_eq!(container_fv.focus_ring_width, Some(2.0));
        assert_eq!(container_fv.focus_ring_offset, Some(2.0));
        assert!(
            meets_wcag(container_ring, tokens.canvas, WcagLevel::UiComponent),
            "{theme} container focus ring vs canvas ({:.2}:1)",
            contrast_ratio(container_ring, tokens.canvas)
        );

        let row_style = virtual_list_row_style(&tokens);
        for (state, flags) in [
            ("resting", PartStateFlags::NONE),
            ("hover", PartStateFlags::HOVER),
            ("pressed", PartStateFlags::PRESSED),
            ("selected", PartStateFlags::SELECTED),
            (
                "selected+hover",
                PartStateFlags::SELECTED | PartStateFlags::HOVER,
            ),
            ("focused", PartStateFlags::FOCUSED),
            (
                "selected+focused",
                PartStateFlags::SELECTED | PartStateFlags::FOCUSED,
            ),
            ("focus-visible", PartStateFlags::FOCUS_VISIBLE),
            (
                "focused+focus-visible",
                PartStateFlags::FOCUSED | PartStateFlags::FOCUS_VISIBLE,
            ),
            (
                "selected+focus-visible",
                PartStateFlags::SELECTED | PartStateFlags::FOCUS_VISIBLE,
            ),
        ] {
            let resolved = row_style.resolve(&PartState::new().with_flag(flags, true));
            let bg = match resolved.background {
                Some(Background::Solid(c)) if c.a > 0 => c,
                _ => container_bg,
            };
            let fg = color_from_rgb(resolved.text_color.expect("row text color"));
            assert!(
                meets_wcag(fg, bg, WcagLevel::AaNormal),
                "{theme} row {state} fg vs bg ({:.2}:1)",
                contrast_ratio(fg, bg)
            );
            assert!(
                meets_wcag(tokens.fg, bg, WcagLevel::UiComponent),
                "{theme} row {state} checkmark vs bg ({:.2}:1)",
                contrast_ratio(tokens.fg, bg)
            );
            if let Some(b_color) = resolved.border_color {
                assert_eq!(resolved.border_width, Some(1.0));
                assert!(
                    meets_wcag(b_color, bg, WcagLevel::UiComponent),
                    "{theme} row {state} border vs bg ({:.2}:1)",
                    contrast_ratio(b_color, bg)
                );
            }
            if flags.contains(PartStateFlags::FOCUS_VISIBLE) {
                let ring = resolved.focus_ring_color.expect("row focus ring");
                assert_eq!(resolved.focus_ring_width, Some(2.0));
                assert_eq!(resolved.focus_ring_offset, Some(-1.0));
                assert!(
                    meets_wcag(ring, bg, WcagLevel::UiComponent),
                    "{theme} row {state} focus ring vs bg ({:.2}:1)",
                    contrast_ratio(ring, bg)
                );
                assert!(
                    meets_wcag(ring, container_bg, WcagLevel::UiComponent),
                    "{theme} row {state} focus ring vs container ({:.2}:1)",
                    contrast_ratio(ring, container_bg)
                );
            }
        }
    }

    let custom_sheet = StyleSheet::from_toml(
        r##"
        [parts.virtual_list.base]
        bg = "#141418"
        border_width = 1
        border_color = "#737373"
        radius = 6

        [parts.virtual_list_row.base]
        bg = "#00000000"
        text_color = "#e4e4e7"
        "##,
    )
    .unwrap();
    let custom_tokens = GeistTokens::from_sheet(&custom_sheet);
    let custom_container = virtual_list_container_style(&custom_tokens).resolve(&PartState::new());
    assert_eq!(
        custom_container.background,
        Some(Background::Solid(Color::from_rgb8(0x14, 0x14, 0x18)))
    );
    assert_eq!(custom_container.radius, Some(6.0));
    let custom_row = virtual_list_row_style(&custom_tokens).resolve(&PartState::new());
    assert_eq!(custom_row.text_color, Some((0xe4, 0xe4, 0xe7)));
}

#[test]
fn virtual_list_mounts_10k_variable_rows_navigates_resizes_scrolls_and_passes_aria_audit() {
    let vp = Size {
        width: 640.0,
        height: 400.0,
    };
    let mut harness = TestHarness::new(VirtualListHarnessApp::new(1.0), vp);

    // 1. O(log N) mounted window (< 35 nodes for 10,000 items) & 0 WAI-ARIA violations.
    let initial_scene = harness.paint_window_scene(WindowId::PRIMARY).unwrap();
    let ring = harness.app().tokens.ring;
    assert!(
        !initial_scene
            .commands()
            .iter()
            .any(|cmd| matches!(cmd, DrawCmd::StrokeRoundedRect { color, .. } if *color == ring)),
        "unfocused VirtualList must not draw a focus indicator"
    );
    let sem = harness.semantics().unwrap();
    let violations = audit_semantics_tree(&sem);
    assert!(violations.is_empty(), "ARIA violations: {violations:?}");

    let list_node = sem.find(ID_LIST).unwrap();
    assert_eq!(list_node.role, Role::Listbox);
    assert_eq!(list_node.set_size, Some(ROW_COUNT));
    assert_eq!(list_node.labelled_by, [ID_LABEL]);
    assert_eq!(list_node.active_descendant, Some(row_id(0)));
    assert!(
        list_node.children.len() < 35,
        "expected < 35 mounted rows for 10k items, got {}",
        list_node.children.len()
    );
    let row0 = sem.find(row_id(0)).unwrap();
    assert_eq!(row0.role, Role::ListboxOption);
    assert_eq!(row0.pos_in_set, Some(1));
    assert_eq!(row0.set_size, Some(ROW_COUNT));
    assert_eq!(row0.selected, Some(false));

    let sb = sem.find(ID_SCROLLBAR).unwrap();
    assert_eq!(sb.role, Role::ScrollBar);
    assert_eq!(sb.controls, [ID_LIST]);

    // 2. Keyboard navigation: Tab -> ArrowDown -> PageDown -> End -> Enter -> Home.
    harness.press_key(Key::Tab);
    assert_eq!(harness.semantics().unwrap().focused, Some(ID_LIST));

    // Focus ring paints on container and focused row when keyboard-focused.
    let focused_scene = harness.paint_window_scene(WindowId::PRIMARY).unwrap();
    let ring_strokes = focused_scene
        .commands()
        .iter()
        .filter(|cmd| matches!(cmd, DrawCmd::StrokeRoundedRect { width, color, .. } if *width == 2.0 && *color == ring))
        .count();
    assert!(
        ring_strokes >= 2,
        "expected focus rings on both container and focused row, got {ring_strokes}"
    );

    harness.press_key(Key::ArrowDown);
    assert_eq!(harness.app().list.focused_index(), Some(1));
    assert_eq!(
        harness
            .semantics()
            .unwrap()
            .find(ID_LIST)
            .unwrap()
            .active_descendant,
        Some(row_id(1))
    );

    harness.press_key(Key::PageDown);
    let after_pgdn = harness.app().list.focused_index().unwrap();
    assert!(after_pgdn > 1);
    harness.press_key(Key::PageUp);
    assert!(harness.app().list.focused_index().unwrap() < after_pgdn);

    harness.press_key(Key::End);
    assert_eq!(harness.app().list.focused_index(), Some(ROW_COUNT - 1));
    assert!(harness.app().list.scroll_y() > 0.0);
    let end_sem = harness.semantics().unwrap();
    assert!(audit_semantics_tree(&end_sem).is_empty());
    let end_list = end_sem.find(ID_LIST).unwrap();
    assert_eq!(end_list.active_descendant, Some(row_id(ROW_COUNT - 1)));
    assert!(end_list.children.len() < 35);
    let last_row = end_sem.find(row_id(ROW_COUNT - 1)).unwrap();
    assert_eq!(last_row.pos_in_set, Some(ROW_COUNT));
    assert_eq!(last_row.set_size, Some(ROW_COUNT));

    harness.press_key(Key::Enter);
    assert_eq!(harness.app().list.selected_index(), Some(ROW_COUNT - 1));
    assert_eq!(
        harness
            .semantics()
            .unwrap()
            .find(row_id(ROW_COUNT - 1))
            .unwrap()
            .selected,
        Some(true)
    );
    let selected_scene = harness.paint_window_scene(WindowId::PRIMARY).unwrap();
    assert!(
        selected_scene
            .commands()
            .iter()
            .any(|cmd| matches!(cmd, DrawCmd::DrawSvg { .. })),
        "selected row must render crisp vector checkmark SVG"
    );
    assert!(
        !selected_scene
            .commands()
            .iter()
            .any(|cmd| matches!(cmd, DrawCmd::DrawText { text, .. } if text.contains('✓'))),
        "must never render raw Unicode checkmark"
    );

    harness.press_key(Key::Home);
    assert_eq!(harness.app().list.focused_index(), Some(0));
    assert_eq!(harness.app().list.scroll_y(), 0.0);
    assert_eq!(
        harness
            .semantics()
            .unwrap()
            .find(ID_LIST)
            .unwrap()
            .active_descendant,
        Some(row_id(0))
    );

    // 3. Wheel-scroll away from focused row 0 -> active_descendant safely omitted & 0 violations!
    let list_center = Point {
        x: harness.app().bounds.x + 120.0,
        y: harness.app().bounds.y + 80.0,
    };
    harness.move_pointer(list_center);
    harness.wheel_steps(0.0, -20.0);
    assert!(harness.app().list.scroll_y() > 300.0);
    let scrolled_sem = harness.semantics().unwrap();
    assert_eq!(scrolled_sem.find(ID_LIST).unwrap().active_descendant, None);
    assert!(audit_semantics_tree(&scrolled_sem).is_empty());

    // 4. Scrollbar thumb hover cursor, drag, and pointer click selection.
    let thumb = harness.app().tree.bounds_of(ID_SCROLLBAR).unwrap();
    let thumb_center = Point {
        x: thumb.x + thumb.width * 0.5,
        y: thumb.y + thumb.height * 0.5,
    };
    harness.move_pointer(thumb_center);
    assert_eq!(
        harness.app().cursor_for(harness.cx().hovered(), false),
        CursorIcon::Grab
    );
    harness.pointer_down(thumb_center);
    assert!(harness.is_pointer_captured());
    assert_eq!(harness.app().cursor_for(None, true), CursorIcon::Grabbing);
    harness.move_pointer(Point {
        x: thumb_center.x,
        y: thumb_center.y + 80.0,
    });
    assert!(harness.app().list.scroll_y() > 50_000.0);
    harness.pointer_up(Point {
        x: thumb_center.x,
        y: thumb_center.y + 80.0,
    });
    assert!(!harness.is_pointer_captured());
    assert!(audit_semantics_tree(&harness.semantics().unwrap()).is_empty());

    // A pointer selection uses the active fill. Keyboard focus has a separate ring.
    let visible_id = harness.semantics().unwrap().find(ID_LIST).unwrap().children[1];
    let visible_idx = row_from_id(visible_id).unwrap();
    let visible_bounds = harness
        .semantics()
        .unwrap()
        .find(visible_id)
        .unwrap()
        .bounds;
    harness.click_at(Point {
        x: visible_bounds.x + 40.0,
        y: visible_bounds.y + visible_bounds.height * 0.5,
    });
    assert_eq!(harness.app().list.focused_index(), Some(visible_idx));
    assert_eq!(harness.app().list.selected_index(), Some(visible_idx));
    assert_eq!(harness.semantics().unwrap().focused, Some(ID_LIST));
    let click_scene = harness.paint_window_scene(WindowId::PRIMARY).unwrap();
    let selected_fill = harness.app().tokens.surface_active;
    assert!(click_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::FillRoundedRect { rect, color, .. }
            if *color == selected_fill && *rect == visible_bounds)
    }));
    assert!(!click_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { width, color, .. } if *width == 1.0 && *color == ring)
    }));

    // 5. Live dynamic row height change via set_item_height updates total_height & mounted row rect.
    let prev_total = harness.app().list.total_height();
    let old_h = harness.app().list.virtualizer().height_of(visible_idx);
    let delta = harness
        .app_mut()
        .list
        .set_item_height(visible_idx, old_h + 40.0);
    assert!((delta - 40.0).abs() < 1e-6);
    assert!((harness.app().list.total_height() - (prev_total + 40.0)).abs() < 1e-6);
    let _ = harness.paint_window_scene(WindowId::PRIMARY).unwrap();
    assert!(audit_semantics_tree(&harness.semantics().unwrap()).is_empty());
}

#[test]
fn virtual_list_renders_cleanly_at_fractional_scales_and_keeps_legacy_row_part() {
    let tokens = GeistTokens::default();
    let mut engine = TextEngine::new();
    let vp = Size {
        width: 640.0,
        height: 400.0,
    };

    for scale in [1.0_f32, 1.25, 1.5, 2.0] {
        let mut harness = TestHarness::new(VirtualListHarnessApp::new(f64::from(scale)), vp);
        let scene = harness.paint_window_scene(WindowId::PRIMARY).unwrap();
        assert!(audit_semantics_tree(&harness.semantics().unwrap()).is_empty());

        let (rect, text, style, align) = scene
            .commands()
            .iter()
            .find_map(|cmd| match cmd {
                DrawCmd::DrawText {
                    rect,
                    text,
                    style,
                    align,
                } if text.as_ref() == "Event #00001" => {
                    Some((*rect, text.as_ref(), *style, *align))
                }
                _ => None,
            })
            .expect("first row title draw command");
        assert_eq!(
            engine.line_metrics(rect, text, style, align, scale).len(),
            1,
            "row title wrapped at scale={scale}"
        );
        let full_rect = Rect {
            width: rect.width + 64.0,
            ..rect
        };
        let full_glyphs: Vec<_> = engine
            .layout_glyphs(full_rect, text, style, align, scale)
            .iter()
            .map(|g| g.cache_key.glyph_id)
            .collect();
        let fitted_glyphs: Vec<_> = engine
            .layout_glyphs(rect, text, style, align, scale)
            .iter()
            .map(|g| g.cache_key.glyph_id)
            .collect();
        assert_eq!(
            fitted_glyphs, full_glyphs,
            "row title clipped at scale={scale}"
        );
    }

    // Legacy virtual_list_row_part remains 100% compatible and passes WAI-ARIA audit.
    let mut vl = VirtualList::new(
        ID_LIST,
        vec![32.0; 10],
        Size {
            width: 300.0,
            height: 160.0,
        },
    );
    vl.select_index(0);
    let visible = vl.visible_items();
    let mut tree = UnstyledTree::default();
    tree.begin_frame(Default::default(), Some(ID_LIST));
    tree.add_overlay(
        PartSpec::new(ID_LIST).semantics(
            SemanticsNode::new(ID_LIST, Role::Listbox, "Legacy list")
                .with_set_size(vl.len())
                .with_active_descendant(row_id(0))
                .with_children([row_id(0)]),
        ),
        Rect {
            x: 0.0,
            y: 0.0,
            width: 300.0,
            height: 160.0,
        },
    );
    tree.add_overlay_child(
        ID_LIST,
        virtual_list_row_part(&vl, &visible[0], row_id(0), "Row 0", &tokens),
        Rect {
            x: 0.0,
            y: 0.0,
            width: 300.0,
            height: 32.0,
        },
    );
    tree.compute_layout(vp);
    let legacy_sem = tree.semantics_tree();
    assert!(audit_semantics_tree(&legacy_sem).is_empty());
    let row0 = legacy_sem.find(row_id(0)).unwrap();
    assert_eq!(row0.pos_in_set, Some(1));
    assert_eq!(row0.set_size, Some(10));
    assert_eq!(row0.selected, Some(true));
}
