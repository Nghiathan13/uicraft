use std::borrow::Cow;

use uicraft::prelude::*;
use uicraft_components::{
    scroll_area::{
        ScrollAreaMetrics, ScrollAreaRenderConfig, handle_scroll_area_event,
        mount_interactive_scroll_area, scroll_area_container_style, scroll_area_drag_cursor,
        scroll_area_metrics, scroll_area_thumb_style, scroll_area_track_style,
        scrollbar_thumb_part,
    },
    tokens::GeistTokens,
};

const ID_LABEL: NodeId = NodeId(100);
const ID_AREA: NodeId = NodeId(101);
const ID_TRACK: NodeId = NodeId(102);
const ID_THUMB: NodeId = NodeId(103);

const ITEM_COUNT: usize = 20;
const ITEM_HEIGHT: f64 = 48.0;
const ITEM_GAP: f64 = 6.0;
const PADDING: f64 = 10.0;

struct ScrollAreaHarnessApp {
    area: ScrollArea,
    tree: UnstyledTree,
    tokens: GeistTokens,
    bounds: Rect,
    metrics: ScrollAreaMetrics,
    hovered: Option<NodeId>,
    pointer: Option<Point>,
    focused: Option<NodeId>,
}

impl ScrollAreaHarnessApp {
    fn new() -> Self {
        let tokens = GeistTokens::default();
        let bounds = Rect {
            x: 16.0,
            y: 44.0,
            width: 460.0,
            height: 220.0,
        };
        let content_h =
            PADDING * 2.0 + ITEM_COUNT as f64 * ITEM_HEIGHT + (ITEM_COUNT - 1) as f64 * ITEM_GAP;
        let area = ScrollArea::new(
            ID_AREA,
            ID_THUMB,
            Size {
                width: bounds.width - 12.0,
                height: bounds.height - 2.0,
            },
            Size {
                width: bounds.width - 12.0,
                height: content_h,
            },
        )
        .with_vertical_track(ID_TRACK);
        let metrics = scroll_area_metrics(bounds, &area);
        Self {
            area,
            tree: UnstyledTree::default(),
            tokens,
            bounds,
            metrics,
            hovered: None,
            pointer: None,
            focused: None,
        }
    }

    fn sync_focus(&mut self, target: Option<NodeId>) {
        self.focused = target;
        self.area
            .set_focused(matches!(target, Some(ID_AREA | ID_THUMB)));
        self.tree.set_focused(target);
    }
}

impl App for ScrollAreaHarnessApp {
    fn layout(&mut self, viewport: Size) {
        self.tree.begin_frame(Default::default(), self.focused);
        let label_style = self.tokens.control_text(self.tokens.fg);
        self.tree.add_overlay(
            PartSpec::new(ID_LABEL)
                .z_index(1)
                .semantics(SemanticsNode::new(
                    ID_LABEL,
                    Role::Label,
                    "Release changelog",
                ))
                .render_slot(move |cx, r, _| {
                    cx.draw_text_left_cow(r, "Release changelog", label_style);
                }),
            Rect {
                x: self.bounds.x,
                y: 16.0,
                width: self.bounds.width,
                height: f64::from(self.tokens.line_height),
            },
        );
        let tokens = self.tokens.clone();
        let config =
            ScrollAreaRenderConfig::new("Release changelog").with_labelled_by(Some(ID_LABEL));
        self.metrics = mount_interactive_scroll_area(
            &mut self.tree,
            &mut self.area,
            self.bounds,
            &config,
            &self.tokens,
            self.pointer,
            move |cx, content_rect| {
                let title_style = TextStyle::new(tokens.font_size, GeistTokens::rgb(tokens.fg))
                    .weight(600)
                    .line_height(tokens.line_height / tokens.font_size.max(1.0));
                let sub_style = tokens.control_text(tokens.fg_muted);
                for idx in 0..ITEM_COUNT {
                    let y = content_rect.y + PADDING + idx as f64 * (ITEM_HEIGHT + ITEM_GAP);
                    let card = Rect {
                        x: content_rect.x + PADDING,
                        y,
                        width: (content_rect.width - PADDING * 2.0).max(0.0),
                        height: ITEM_HEIGHT,
                    };
                    cx.fill_rounded_rect(card, tokens.radius_ctrl, tokens.surface_elevated);
                    cx.stroke_rounded_rect(card, tokens.radius_ctrl, 1.0, tokens.border);
                    let title_rect = Rect {
                        x: card.x + 10.0,
                        y: card.y + 6.0,
                        width: (card.width - 20.0).max(0.0),
                        height: f64::from(tokens.line_height),
                    };
                    let sub_rect = Rect {
                        x: card.x + 10.0,
                        y: title_rect.y + f64::from(tokens.line_height) + 2.0,
                        width: (card.width - 20.0).max(0.0),
                        height: f64::from(tokens.line_height),
                    };
                    cx.draw_text_left_cow(
                        title_rect,
                        Cow::Owned(format!("v0.{}.0 — Release notes", 52 - idx)),
                        title_style,
                    );
                    cx.draw_text_left_cow(
                        sub_rect,
                        Cow::Owned(format!("Entry #{:02} verified at scale", idx + 1)),
                        sub_style,
                    );
                }
            },
        );
        self.tree.compute_layout(viewport);
    }

    fn hit_test(&self, point: Point) -> Option<NodeId> {
        self.tree.hit_test(point)
    }

    fn cursor_for(&self, hovered: Option<NodeId>, _captured: bool) -> CursorIcon {
        scroll_area_drag_cursor(&self.area).unwrap_or_else(|| self.tree.cursor_for(hovered))
    }

    fn on_event(&mut self, event: InputEvent, cx: &mut RuntimeCx) {
        cx.apply_effects(&self.tree.on_input_event(&event));
        match &event {
            InputEvent::PointerMoved { target, position } => {
                self.hovered = *target;
                let pointer_inside = self.bounds.contains(*position);
                if self
                    .pointer
                    .is_some_and(|point| self.bounds.contains(point))
                    != pointer_inside
                {
                    cx.request_redraw();
                }
                self.pointer = Some(*position);
            }
            InputEvent::KeyDown {
                key: Key::Tab,
                modifiers,
                ..
            } if !modifiers.ctrl && !modifiers.alt && !modifiers.meta => {
                let next = match (self.focused, modifiers.shift) {
                    (None, false) => Some(ID_AREA),
                    (Some(ID_AREA), false) => Some(ID_THUMB),
                    (Some(ID_THUMB), false) => None,
                    (None, true) => Some(ID_THUMB),
                    (Some(ID_THUMB), true) => Some(ID_AREA),
                    (Some(ID_AREA), true) => None,
                    _ => None,
                };
                self.sync_focus(next);
                cx.request_redraw();
                return;
            }
            _ => {}
        }

        let Some(eff) = handle_scroll_area_event(&self.tree, &mut self.area, &event) else {
            return;
        };
        cx.apply_effects(&eff);
        if let Some(target) = eff.iter().rev().find_map(|e| match e {
            Effect::SetFocus(id) => Some(*id),
            _ => None,
        }) {
            self.sync_focus(Some(target));
        } else if eff.contains(&Effect::ClearFocus) {
            self.sync_focus(None);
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
fn scroll_area_styles_meet_wcag_aa_contrast_across_all_themes_and_honor_overrides() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        let container_style = scroll_area_container_style(&tokens);
        let container = container_style.resolve(&PartState::new());
        assert_eq!(container.radius, Some(tokens.radius_ctrl));
        let Some(Background::Solid(container_bg)) = container.background else {
            panic!("{theme} scroll_area container must have a solid background");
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

        let track_resolved = scroll_area_track_style(&tokens).resolve(&PartState::new());
        let track_bg = match track_resolved.background {
            Some(Background::Solid(c)) if c.a > 0 => c,
            _ => container_bg,
        };

        let thumb_style = scroll_area_thumb_style(&tokens);
        for (state_name, flags) in [
            ("resting", PartStateFlags::NONE),
            ("hover", PartStateFlags::HOVER),
            ("pressed", PartStateFlags::PRESSED),
            ("focus-visible", PartStateFlags::FOCUS_VISIBLE),
        ] {
            let resolved = thumb_style.resolve(&PartState::new().with_flag(flags, true));
            let Some(Background::Solid(thumb_bg)) = resolved.background else {
                panic!("{theme} thumb {state_name} must have solid background");
            };
            for (bg_name, bg) in [("container_bg", container_bg), ("track_bg", track_bg)] {
                assert!(
                    meets_wcag(thumb_bg, bg, WcagLevel::UiComponent),
                    "{theme} thumb {state_name} vs {bg_name} ({:.2}:1)",
                    contrast_ratio(thumb_bg, bg)
                );
            }
            if flags.contains(PartStateFlags::FOCUS_VISIBLE) {
                let ring = resolved.focus_ring_color.expect("thumb focus ring");
                assert_eq!(resolved.focus_ring_width, Some(2.0));
                assert_eq!(resolved.focus_ring_offset, Some(1.0));
                assert!(
                    meets_wcag(ring, track_bg, WcagLevel::UiComponent),
                    "{theme} thumb focus ring vs track_bg ({:.2}:1)",
                    contrast_ratio(ring, track_bg)
                );
                assert!(
                    meets_wcag(ring, container_bg, WcagLevel::UiComponent),
                    "{theme} thumb focus ring vs container_bg ({:.2}:1)",
                    contrast_ratio(ring, container_bg)
                );
            }
        }
    }

    let custom_sheet = StyleSheet::from_toml(
        r##"
        [parts.scroll_area.base]
        bg = "#121318"
        border_width = 1
        border_color = "#7a7a85"
        radius = 6

        [parts.scroll_area_track.base]
        bg = "#1c1e26"
        radius = 4

        [parts.scroll_area_thumb.base]
        bg = "#a1a1aa"
        radius = 4
        "##,
    )
    .unwrap();
    let custom_tokens = GeistTokens::from_sheet(&custom_sheet);
    let custom_container = scroll_area_container_style(&custom_tokens).resolve(&PartState::new());
    assert_eq!(
        custom_container.background,
        Some(Background::Solid(Color::from_rgb8(0x12, 0x13, 0x18)))
    );
    assert_eq!(custom_container.radius, Some(6.0));
    let custom_track = scroll_area_track_style(&custom_tokens).resolve(&PartState::new());
    assert_eq!(
        custom_track.background,
        Some(Background::Solid(Color::from_rgb8(0x1c, 0x1e, 0x26)))
    );
    let custom_thumb = scroll_area_thumb_style(&custom_tokens).resolve(&PartState::new());
    assert_eq!(
        custom_thumb.background,
        Some(Background::Solid(Color::from_rgb8(0xa1, 0xa1, 0xaa)))
    );
}

#[test]
fn mount_scroll_area_supports_keyboard_wheel_thumb_drag_track_jump_semantics_and_scales() {
    let vp = Size {
        width: 520.0,
        height: 320.0,
    };
    let mut harness = TestHarness::new(ScrollAreaHarnessApp::new(), vp);

    // 1. Initial ARIA tree & unfocused visual state.
    let initial_scene = harness.paint_window_scene(WindowId::PRIMARY).unwrap();
    let ring = harness.app().tokens.ring;
    assert!(
        !initial_scene
            .commands()
            .iter()
            .any(|cmd| matches!(cmd, DrawCmd::StrokeRoundedRect { color, .. } if *color == ring)),
        "unfocused ScrollArea must not draw focus ring"
    );
    let sem = harness.semantics().unwrap();
    assert!(audit_semantics_tree(&sem).is_empty());

    let region = sem.find(ID_AREA).unwrap();
    assert_eq!(region.role, Role::Region);
    assert_eq!(region.labelled_by, [ID_LABEL]);
    assert_eq!(region.children, [ID_THUMB]);

    let sb = sem.find(ID_THUMB).unwrap();
    assert_eq!(sb.role, Role::ScrollBar);
    assert_eq!(sb.controls, [ID_AREA]);
    assert_eq!(sb.orientation, Some(Orientation::Vertical));
    assert_eq!(sb.value, Some(0.0));
    assert_eq!(sb.value_text.as_deref(), Some("0%"));

    // 2. Tab focuses Region, second Tab focuses ScrollBar, keyboard scrolling works.
    harness.press_key(Key::Tab);
    assert_eq!(harness.semantics().unwrap().focused, Some(ID_AREA));
    let focused_scene = harness.paint_window_scene(WindowId::PRIMARY).unwrap();
    assert!(
        focused_scene
            .commands()
            .iter()
            .any(|cmd| matches!(cmd, DrawCmd::StrokeRoundedRect { width, color, .. } if *width == 2.0 && *color == ring)),
        "Tab-focused ScrollArea region must paint focus ring"
    );

    harness.press_key(Key::ArrowDown);
    assert_eq!(harness.app().area.offset_y(), 40.0);
    harness.press_key(Key::ArrowUp);
    assert_eq!(harness.app().area.offset_y(), 0.0);

    harness.press_key(Key::PageDown);
    let after_pgdn = harness.app().area.offset_y();
    assert!(after_pgdn > 100.0);
    harness.press_key(Key::Space);
    assert!(harness.app().area.offset_y() > after_pgdn);
    harness.press_key_with(
        Key::Space,
        Modifiers {
            shift: true,
            ..Default::default()
        },
    );
    assert!((harness.app().area.offset_y() - after_pgdn).abs() < 1e-6);
    harness.press_key(Key::PageUp);
    assert_eq!(harness.app().area.offset_y(), 0.0);

    harness.press_key(Key::End);
    let max_y = harness.app().area.max_scroll_y();
    assert_eq!(harness.app().area.offset_y(), max_y);
    assert_eq!(
        harness
            .semantics()
            .unwrap()
            .find(ID_THUMB)
            .unwrap()
            .value_text
            .as_deref(),
        Some("100%")
    );
    harness.press_key(Key::Home);
    assert_eq!(harness.app().area.offset_y(), 0.0);

    harness.press_key(Key::Tab);
    assert_eq!(harness.semantics().unwrap().focused, Some(ID_THUMB));
    let thumb_focused_scene = harness.paint_window_scene(WindowId::PRIMARY).unwrap();
    assert!(
        thumb_focused_scene
            .commands()
            .iter()
            .any(|cmd| matches!(cmd, DrawCmd::StrokeRoundedRect { width, color, .. } if *width == 2.0 && *color == ring)),
        "Tab-focused ScrollBar thumb must paint focus ring"
    );

    // 3. Mouse wheel scrolling inside viewport.
    let vp_rect = harness.app().metrics.viewport_rect;
    harness.move_pointer(Point {
        x: vp_rect.x + vp_rect.width * 0.5,
        y: vp_rect.y + vp_rect.height * 0.5,
    });
    harness.wheel_steps(0.0, -3.0);
    assert!(harness.app().area.offset_y() > 0.0);

    // Reset to top before thumb drag & track click.
    harness.press_key(Key::Home);
    assert_eq!(harness.app().area.offset_y(), 0.0);

    // 4. Scrollbar thumb hover cursor, drag with CapturePointer + Grabbing, and WindowFocused(false) cleanup.
    let thumb = harness.app().tree.bounds_of(ID_THUMB).unwrap();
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
        y: thumb_center.y + 60.0,
    });
    assert!(harness.app().area.offset_y() > 200.0);
    harness.pointer_up(Point {
        x: thumb_center.x,
        y: thumb_center.y + 60.0,
    });
    assert!(!harness.is_pointer_captured());

    // WindowFocused(false) cancels active drag cleanly.
    let thumb_mid = harness.app().tree.bounds_of(ID_THUMB).unwrap();
    harness.pointer_down(Point {
        x: thumb_mid.x + thumb_mid.width * 0.5,
        y: thumb_mid.y + thumb_mid.height * 0.5,
    });
    assert!(harness.is_pointer_captured());
    assert!(harness.app().area.is_dragging());
    harness
        .cx_mut()
        .open_window(WindowId(2), WindowConfig::new("Secondary", 120.0, 120.0));
    harness.wake(0);
    harness.focus_window(WindowId::PRIMARY);
    harness.focus_window(WindowId(2));
    assert!(!harness.is_pointer_captured());
    assert!(!harness.app().area.is_dragging());
    harness.focus_window(WindowId::PRIMARY);
    harness.close_window(WindowId(2));

    // 5. The default track press jumps once and does not capture the pointer.
    let track = harness.app().metrics.v_track_rect;
    let track_press = Point {
        x: track.x + track.width * 0.5,
        y: track.y + track.height - 6.0,
    };
    harness.move_pointer(track_press);
    assert_eq!(harness.hovered(), Some(ID_TRACK));
    assert_eq!(
        harness.app().cursor_for(harness.hovered(), false),
        CursorIcon::Default
    );
    harness.pointer_down(track_press);
    let jumped = harness.app().area.offset_y();
    assert!(jumped > max_y * 0.7);
    assert!(!harness.is_pointer_captured());
    let moved = Point {
        y: track.y + 100.0,
        ..track_press
    };
    harness.move_pointer(moved);
    harness.pointer_up(moved);
    assert_eq!(harness.app().area.offset_y(), jumped);

    // 6. SemanticAction::{Increment, Decrement, SetValue} on ScrollBar thumb.
    harness.semantic_action(ID_THUMB, SemanticAction::SetValue(0.0));
    assert_eq!(harness.app().area.offset_y(), 0.0);
    harness.semantic_action(ID_THUMB, SemanticAction::Increment);
    assert_eq!(harness.app().area.offset_y(), 40.0);
    harness.semantic_action(ID_THUMB, SemanticAction::Decrement);
    assert_eq!(harness.app().area.offset_y(), 0.0);
    harness.semantic_action(ID_THUMB, SemanticAction::SetValue(max_y * 0.5));
    assert!((harness.app().area.scroll_progress_y() - 0.5).abs() < 0.01);
    assert_eq!(
        harness
            .semantics()
            .unwrap()
            .find(ID_THUMB)
            .unwrap()
            .value_text
            .as_deref(),
        Some("50%")
    );
    assert!(audit_semantics_tree(&harness.semantics().unwrap()).is_empty());

    // 7. Fractional scales [1.0, 1.25, 1.5, 2.0] render cleanly without text wrap/clipping or ARIA violations.
    let mut engine = TextEngine::new();
    for scale in [1.0_f32, 1.25, 1.5, 2.0] {
        let mut scaled = TestHarness::new(ScrollAreaHarnessApp::new(), vp);
        scaled
            .app_mut()
            .layout_window_with_text(WindowId::PRIMARY, vp, scale, &mut engine);
        let scene = scaled.paint_window_scene(WindowId::PRIMARY).unwrap();
        assert!(audit_semantics_tree(&scaled.semantics().unwrap()).is_empty());

        let mut renderer = uicraft::runtime::SoftwareRenderer::new(
            (vp.width * f64::from(scale)).round() as u32,
            (vp.height * f64::from(scale)).round() as u32,
        )
        .unwrap();
        renderer.render_scene(&scene, &mut engine, f64::from(scale));

        let (rect, text, style, align) = scene
            .commands()
            .iter()
            .find_map(|cmd| match cmd {
                DrawCmd::DrawText {
                    rect,
                    text,
                    style,
                    align,
                } if text.as_ref() == "v0.52.0 — Release notes" => {
                    Some((*rect, text.as_ref(), *style, *align))
                }
                _ => None,
            })
            .expect("first changelog heading draw command");
        assert_eq!(
            engine.line_metrics(rect, text, style, align, scale).len(),
            1,
            "heading wrapped at scale={scale}"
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
            "heading clipped at scale={scale}"
        );
    }

    // 8. Legacy `scrollbar_thumb_part` keeps working with Role::ScrollBar semantics & Grab cursor.
    let mut legacy = ScrollArea::new(
        ID_AREA,
        ID_THUMB,
        Size {
            width: 200.0,
            height: 160.0,
        },
        Size {
            width: 200.0,
            height: 640.0,
        },
    );
    let _ = legacy.scroll_to(0.0, 240.0);
    let (thumb_spec, thumb_rect) = scrollbar_thumb_part(
        &legacy,
        ID_THUMB,
        Rect {
            x: 0.0,
            y: 0.0,
            width: 200.0,
            height: 160.0,
        },
        &GeistTokens::default(),
    )
    .expect("legacy scrollbar thumb");
    assert_eq!(thumb_spec.cursor, Some(CursorIcon::Grab));
    let sem_node = thumb_spec.semantics.as_ref().unwrap();
    assert_eq!(sem_node.role, Role::ScrollBar);
    assert_eq!(sem_node.controls, [ID_AREA]);
    assert_eq!(sem_node.value_text.as_deref(), Some("50%"));
    assert!(thumb_rect.height >= 24.0);
}
