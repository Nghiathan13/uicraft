use uicraft::prelude::*;
use uicraft_components::{
    carousel::{
        CarouselMetrics, CarouselRenderConfig, CarouselSlide, carousel_container_style,
        carousel_dot_part, carousel_dot_style, carousel_nav_button_part, carousel_nav_button_style,
        carousel_next_svg, carousel_pause_button_part, carousel_pause_svg, carousel_play_svg,
        carousel_prev_svg, carousel_stage_style, mount_carousel,
    },
    tokens::GeistTokens,
};

const ID_REGION: NodeId = NodeId(100);
const ID_HEADING: NodeId = NodeId(101);
const ID_PAUSE: NodeId = NodeId(102);
const ID_PREV: NodeId = NodeId(103);
const ID_NEXT: NodeId = NodeId(104);
const ID_PANEL: NodeId = NodeId(105);
const ID_TABLIST: NodeId = NodeId(106);
const ID_STATUS: NodeId = NodeId(107);
const DOT_IDS: [NodeId; 4] = [NodeId(110), NodeId(111), NodeId(112), NodeId(113)];
const CONTENT_IDS: [NodeId; 4] = [NodeId(120), NodeId(121), NodeId(122), NodeId(123)];
const TIMER_AUTOPLAY: TimerId = TimerId(500);

fn sample_slides() -> Vec<CarouselSlide> {
    vec![
        CarouselSlide::new(
            "Release v0.4",
            "Zero-dependency behavior core",
            "Atomic state machines for focus, selection, and timers with deterministic testing.",
            "crates/uicraft-behaviors",
        ),
        CarouselSlide::new(
            "Accessibility",
            "100% WAI-ARIA 1.2 auto-semantics",
            "Validated roles, live-region rules, and AccessKit tree nodes mounted automatically.",
            "audit_semantics_tree()",
        ),
        CarouselSlide::new(
            "Rendering",
            "Dual GPU + CPU pipeline",
            "Subpixel glyph shaping, SDF rounded clips, and crisp vector SVG icons at any DPI.",
            "1.0x - 2.0x HiDPI",
        ),
        CarouselSlide::new(
            "Theming",
            "Live TOML token presets",
            "Switch seamlessly between Geist Light, Geist Dark, and custom part overrides.",
            "styles/theme.toml",
        ),
    ]
}

struct CarouselHarnessApp {
    carousel: Carousel,
    slides: Vec<CarouselSlide>,
    tree: UnstyledTree,
    tokens: GeistTokens,
    bounds: Rect,
    metrics: Option<CarouselMetrics>,
    hovered: Option<NodeId>,
    focused: Option<NodeId>,
}

impl CarouselHarnessApp {
    fn new(loop_slides: bool) -> Self {
        let carousel = Carousel::new(
            ID_REGION,
            ID_PREV,
            ID_NEXT,
            ID_STATUS,
            ID_TABLIST,
            DOT_IDS.to_vec(),
        )
        .with_pause_button(ID_PAUSE)
        .with_slide_panel(ID_PANEL)
        .with_loop(loop_slides)
        .with_autoplay(TIMER_AUTOPLAY, 4_000);
        Self {
            carousel,
            slides: sample_slides(),
            tree: UnstyledTree::default(),
            tokens: GeistTokens::default(),
            bounds: Rect {
                x: 20.0,
                y: 20.0,
                width: 560.0,
                height: 264.0,
            },
            metrics: None,
            hovered: None,
            focused: None,
        }
    }

    fn with_tokens(mut self, tokens: GeistTokens) -> Self {
        self.tokens = tokens;
        self
    }

    fn sync_focus(&mut self, target: Option<NodeId>, cx: &mut RuntimeCx) {
        let owned = target.filter(|id| self.carousel.owns_node(*id));
        self.focused = target;
        self.tree.set_focused(target);
        cx.apply_effects(&self.carousel.set_focused_control(owned));
    }
}

impl App for CarouselHarnessApp {
    fn on_init(&mut self, cx: &mut RuntimeCx) {
        self.carousel
            .set_reduced_motion(cx.preferences().prefers_reduced_motion());
        cx.apply_effects(&self.carousel.start_autoplay());
        self.layout(cx.viewport());
        cx.request_redraw();
    }

    fn layout(&mut self, viewport: Size) {
        self.tree.begin_frame(Default::default(), self.focused);
        self.tree.set_focused(self.focused);
        let detail = if self.carousel.is_reduced_motion() {
            "Paused (reduced motion)"
        } else if self.carousel.is_paused_by_user() {
            "Paused"
        } else if self.carousel.is_hovered() {
            "Paused (hover)"
        } else if self.carousel.is_focused() {
            "Paused (focus)"
        } else if self.carousel.is_autoplay_running() {
            "Auto-rotating"
        } else {
            "Manual"
        };
        let config = CarouselRenderConfig::new("Release highlights")
            .with_heading_id(ID_HEADING)
            .with_slide_content_ids(CONTENT_IDS)
            .with_status_detail(detail);
        self.metrics = Some(mount_carousel(
            &mut self.tree,
            &self.carousel,
            &self.slides,
            self.bounds,
            &config,
            &self.tokens,
        ));
        self.tree.compute_layout(viewport);
    }

    fn hit_test(&self, point: Point) -> Option<NodeId> {
        self.tree.hit_test(point)
    }

    fn cursor_for(&self, hovered: Option<NodeId>, _captured: bool) -> CursorIcon {
        self.tree.cursor_for(hovered)
    }

    fn on_window_pointer_left(&mut self, window: WindowId, cx: &mut RuntimeCx) {
        if window.is_primary() {
            self.hovered = None;
            cx.apply_effects(&self.carousel.set_hovered(false));
        }
    }

    fn on_window_event(&mut self, window: WindowId, event: InputEvent, cx: &mut RuntimeCx) {
        if window.is_primary() {
            self.on_event(event, cx);
        }
    }

    fn on_event(&mut self, event: InputEvent, cx: &mut RuntimeCx) {
        cx.apply_effects(&self.tree.on_input_event(&event));
        match &event {
            InputEvent::PreferencesChanged(prefs) => {
                let eff = self
                    .carousel
                    .set_reduced_motion(prefs.prefers_reduced_motion());
                cx.apply_effects(&eff);
                if !eff.is_empty() {
                    self.layout(cx.viewport());
                    cx.request_redraw();
                }
                return;
            }
            InputEvent::PointerMoved { position, target } => {
                self.hovered = *target;
                let over = self
                    .metrics
                    .as_ref()
                    .is_some_and(|m| m.container_rect.contains(*position))
                    || target.is_some_and(|id| self.carousel.owns_node(id));
                let eff = self.carousel.set_hovered(over);
                cx.apply_effects(&eff);
                if !eff.is_empty() {
                    self.layout(cx.viewport());
                    cx.request_redraw();
                }
                return;
            }
            InputEvent::KeyDown {
                key: Key::Tab,
                modifiers,
                ..
            } if !modifiers.ctrl && !modifiers.alt && !modifiers.meta => {
                let order: Vec<_> = self.carousel.tab_order().collect();
                let next = match self
                    .focused
                    .and_then(|id| order.iter().position(|x| *x == id))
                {
                    Some(i) if modifiers.shift => {
                        if i == 0 {
                            None
                        } else {
                            Some(order[i - 1])
                        }
                    }
                    Some(i) => order.get(i + 1).copied(),
                    None if modifiers.shift => order.last().copied(),
                    None => order.first().copied(),
                };
                self.sync_focus(next, cx);
                self.layout(cx.viewport());
                cx.request_redraw();
                return;
            }
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                target,
                ..
            } if target.is_none_or(|id| !self.carousel.owns_node(id)) => {
                if self.focused.is_some() {
                    self.sync_focus(None, cx);
                    self.layout(cx.viewport());
                    cx.request_redraw();
                }
                return;
            }
            _ => {}
        }

        let eff = self.carousel.handle_event(&event);
        cx.apply_effects(&eff);
        if let Some(next_focus) = eff.iter().rev().find_map(|e| match e {
            Effect::SetFocus(id) => Some(*id),
            _ => None,
        }) {
            self.sync_focus(Some(next_focus), cx);
        } else if eff.contains(&Effect::ClearFocus) {
            self.sync_focus(None, cx);
        }
        if !eff.is_empty() {
            self.layout(cx.viewport());
            cx.request_redraw();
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
fn carousel_styles_dots_and_overrides_meet_wcag_aa_across_all_themes() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for svg in [
        carousel_prev_svg(),
        carousel_next_svg(),
        carousel_pause_svg(),
        carousel_play_svg(),
    ] {
        assert!(SvgIcon::parse(svg).is_ok());
    }

    for (theme, tokens) in themes {
        // Container style
        let container = carousel_container_style(&tokens).resolve(&PartState::new());
        assert_eq!(container.radius, Some(tokens.radius_ctrl));
        let Some(Background::Solid(container_bg)) = container.background else {
            panic!("{theme} container must have a solid background");
        };
        assert_eq!(container.border_color, Some(tokens.border));
        assert_eq!(container.border_width, Some(1.0));
        let (cr, cg, cb) = container.text_color.expect("container text color");
        assert!(
            meets_wcag(
                Color::from_rgb8(cr, cg, cb),
                container_bg,
                WcagLevel::AaNormal
            ),
            "{theme} container text contrast"
        );

        // Stage style
        let stage = carousel_stage_style(&tokens).resolve(&PartState::new());
        let Some(Background::Solid(stage_bg)) = stage.background else {
            panic!("{theme} stage must have a solid background");
        };
        assert_eq!(stage.border_color, Some(tokens.border));
        assert_eq!(stage.border_width, Some(1.0));
        let (sr, sg, sb) = stage.text_color.expect("stage text color");
        assert!(
            meets_wcag(Color::from_rgb8(sr, sg, sb), stage_bg, WcagLevel::AaNormal),
            "{theme} stage text contrast"
        );

        // Nav / Pause button style
        let nav_style = carousel_nav_button_style(&tokens);
        for (state_name, flags) in [
            ("resting", PartStateFlags::NONE),
            ("hover", PartStateFlags::HOVER),
            ("pressed", PartStateFlags::PRESSED),
        ] {
            let nav = nav_style.resolve(&PartState::new().with_flag(flags, true));
            let Some(Background::Solid(bg)) = nav.background else {
                panic!("{theme} nav {state_name} must have solid bg");
            };
            assert_eq!(nav.border_color, Some(tokens.border));
            assert_eq!(nav.border_width, Some(1.0));
            let (nr, ng, nb) = nav.text_color.expect("nav fg");
            assert!(
                meets_wcag(Color::from_rgb8(nr, ng, nb), bg, WcagLevel::AaNormal),
                "{theme} nav {state_name} fg contrast"
            );
        }
        let nav_fv =
            nav_style.resolve(&PartState::new().with_flag(PartStateFlags::FOCUS_VISIBLE, true));
        let nav_ring = nav_fv.focus_ring_color.expect("nav focus ring");
        assert!(meets_wcag(nav_ring, container_bg, WcagLevel::UiComponent));

        // Active & inactive dots across rest, hover, and focus-visible
        for active in [false, true] {
            let dot = carousel_dot_part(NodeId(1), active, 0, &tokens);
            assert_eq!(dot.cursor, Some(CursorIcon::Pointer));
            assert!(dot.interactive);
            let dot_style = carousel_dot_style(active, &tokens);
            for (state_name, flags) in [
                ("rest", PartStateFlags::NONE),
                ("hover", PartStateFlags::HOVER),
            ] {
                let resolved = dot_style.resolve(&PartState::new().with_flag(flags, true));
                let Some(Background::Solid(fill)) = resolved.background else {
                    panic!("{theme} dot active={active} {state_name} must have solid fill");
                };
                for (bg_name, bg) in [
                    ("canvas", tokens.canvas),
                    ("surface", tokens.surface),
                    ("surface_elevated", tokens.surface_elevated),
                ] {
                    assert!(
                        meets_wcag(fill, bg, WcagLevel::UiComponent),
                        "{theme} dot active={active} {state_name} vs {bg_name} ({:.2}:1)",
                        contrast_ratio(fill, bg)
                    );
                }
            }
            let fv =
                dot_style.resolve(&PartState::new().with_flag(PartStateFlags::FOCUS_VISIBLE, true));
            assert_eq!(fv.focus_ring_width, Some(2.0));
            assert_eq!(fv.focus_ring_offset, Some(2.0));
            let ring = fv.focus_ring_color.expect("dot focus ring");
            assert!(meets_wcag(ring, tokens.surface, WcagLevel::UiComponent));
        }
    }

    // Legacy builders preserved
    let legacy_nav =
        carousel_nav_button_part(NodeId(2), "<", "Prev", false, &GeistTokens::default());
    assert!(legacy_nav.interactive);
    assert_eq!(legacy_nav.cursor, Some(CursorIcon::Pointer));
    let pause_car = Carousel::new(
        ID_REGION,
        ID_PREV,
        ID_NEXT,
        ID_STATUS,
        ID_TABLIST,
        DOT_IDS.to_vec(),
    )
    .with_pause_button(ID_PAUSE);
    let pause_part = carousel_pause_button_part(&pause_car, ID_PAUSE, &GeistTokens::default());
    let rotation = pause_part.semantics.unwrap();
    assert_eq!(rotation.label.as_ref(), "Pause automatic slide rotation");
    assert_eq!(rotation.pressed, None);

    // TOML [parts.carousel] override test
    let custom_sheet = StyleSheet::from_toml(
        r##"
        [parts.carousel.base]
        bg = "#14161f"
        border_width = 2
        border_color = "#9ca3af"
        radius = 14
        text_color = "#f9fafb"
        "##,
    )
    .unwrap();
    let custom_tokens = GeistTokens::from_sheet(&custom_sheet);
    let custom = carousel_container_style(&custom_tokens).resolve(&PartState::new());
    assert_eq!(
        custom.background,
        Some(Background::Solid(Color::from_rgb8(0x14, 0x16, 0x1f)))
    );
    assert_eq!(custom.border_width, Some(2.0));
    assert_eq!(custom.radius, Some(14.0));
}

#[test]
fn mount_carousel_end_to_end_autoplay_hover_pause_keyboard_reduced_motion_and_scales() {
    let vp = Size {
        width: 620.0,
        height: 320.0,
    };
    let mut harness = TestHarness::new(CarouselHarnessApp::new(true), vp);

    // 1. Initial audit: auto-rotating -> LiveRegion::Off, TabPanel labelled by active dot, only active slide in tree!
    let sem0 = harness.semantics().unwrap();
    assert!(audit_semantics_tree(&sem0).is_empty());
    let region = sem0.find(ID_REGION).unwrap();
    assert_eq!(region.role, Role::Region);
    assert_eq!(region.role_description.as_deref(), Some("carousel"));
    assert_eq!(region.labelled_by, vec![ID_HEADING]);
    assert_eq!(sem0.find(ID_PANEL).unwrap().role, Role::TabPanel);
    assert_eq!(sem0.find(ID_PANEL).unwrap().labelled_by, vec![DOT_IDS[0]]);
    assert_eq!(sem0.find(ID_PANEL).unwrap().children, CONTENT_IDS);
    assert_eq!(
        sem0.find(CONTENT_IDS[1]).unwrap().label,
        sample_slides()[0].title
    );
    assert_eq!(
        sem0.find(CONTENT_IDS[2]).unwrap().label,
        sample_slides()[0].description
    );
    assert_eq!(sem0.find(ID_TABLIST).unwrap().role, Role::TabList);
    assert_eq!(sem0.find(ID_STATUS).unwrap().role, Role::Status);
    assert_eq!(sem0.find(ID_STATUS).unwrap().label.as_ref(), "Slide 1 of 4");
    assert_eq!(sem0.find(ID_STATUS).unwrap().live, LiveRegion::Off);
    assert!(sem0.find(ID_STATUS).unwrap().live_atomic);
    let picker_bounds = DOT_IDS.map(|id| harness.app().tree.bounds_of(id).unwrap());
    assert!(
        picker_bounds
            .iter()
            .all(|rect| rect.width == 24.0 && rect.height == 24.0)
    );
    let inactive = picker_bounds[1];
    assert_eq!(
        harness.app().hit_test(Point {
            x: inactive.x + 1.0,
            y: inactive.y + 1.0
        }),
        Some(DOT_IDS[1])
    );
    assert_eq!(sem0.find(DOT_IDS[0]).unwrap().controls, vec![ID_PANEL]);
    assert_eq!(sem0.find(DOT_IDS[0]).unwrap().pos_in_set, Some(1));
    assert_eq!(sem0.find(DOT_IDS[0]).unwrap().set_size, Some(4));

    // 2. Autoplay timer tick advances slide 0 -> 1.
    harness.advance_time(4_000);
    assert_eq!(harness.app().carousel.active_index(), 1);
    let sem1 = harness.semantics().unwrap();
    assert_eq!(sem1.find(ID_STATUS).unwrap().label.as_ref(), "Slide 2 of 4");
    assert_eq!(sem1.find(ID_PANEL).unwrap().labelled_by, vec![DOT_IDS[1]]);
    assert_eq!(
        sem1.find(CONTENT_IDS[2]).unwrap().label,
        sample_slides()[1].description
    );
    assert!(sem1.find(DOT_IDS[0]).unwrap().controls.is_empty());
    assert_eq!(sem1.find(DOT_IDS[1]).unwrap().controls, vec![ID_PANEL]);
    assert_eq!(
        DOT_IDS.map(|id| harness.app().tree.bounds_of(id).unwrap()),
        picker_bounds
    );
    assert!(audit_semantics_tree(&sem1).is_empty());

    // 3. Hovering stage pauses autoplay (LiveRegion::Polite); leaving resumes autoplay!
    let stage_rect = harness.app().metrics.as_ref().unwrap().stage_rect;
    harness.move_pointer(Point {
        x: stage_rect.x + stage_rect.width * 0.5,
        y: stage_rect.y + stage_rect.height * 0.5,
    });
    assert!(harness.app().carousel.is_hovered());
    assert!(harness.app().carousel.is_autoplay_paused());
    assert_eq!(
        harness.semantics().unwrap().find(ID_STATUS).unwrap().live,
        LiveRegion::Polite
    );
    harness.advance_time(8_000);
    assert_eq!(harness.app().carousel.active_index(), 1);

    harness.leave_pointer();
    assert!(!harness.app().carousel.is_hovered());
    assert!(harness.app().carousel.is_autoplay_running());
    assert_eq!(
        harness.semantics().unwrap().find(ID_STATUS).unwrap().live,
        LiveRegion::Off
    );
    harness.advance_time(4_000);
    assert_eq!(harness.app().carousel.active_index(), 2);

    // 4. The rotation button exposes the next action and resumes when the pointer leaves.
    harness.click_node(ID_PAUSE);
    assert!(harness.app().carousel.is_paused_by_user());
    let paused = harness.semantics().unwrap();
    assert_eq!(
        paused.find(ID_PAUSE).unwrap().label.as_ref(),
        "Start automatic slide rotation"
    );
    assert_eq!(paused.find(ID_PAUSE).unwrap().pressed, None);
    assert!(audit_semantics_tree(&harness.semantics().unwrap()).is_empty());

    harness.click_node(ID_PAUSE);
    assert!(!harness.app().carousel.is_paused_by_user());
    assert_eq!(
        harness
            .semantics()
            .unwrap()
            .find(ID_PAUSE)
            .unwrap()
            .label
            .as_ref(),
        "Pause automatic slide rotation"
    );
    // Clear hover + focus by leaving pointer & clicking outside container.
    harness.leave_pointer();
    harness.pointer_down(Point { x: 2.0, y: 2.0 });
    harness.pointer_up(Point { x: 2.0, y: 2.0 });
    assert!(harness.app().carousel.is_autoplay_running());

    // 5. Prev/Next buttons wrap around.
    harness.click_node(ID_NEXT);
    assert_eq!(harness.app().carousel.active_index(), 3);
    harness.click_node(ID_NEXT);
    assert_eq!(harness.app().carousel.active_index(), 0);
    harness.click_node(ID_PREV);
    assert_eq!(harness.app().carousel.active_index(), 3);

    // 6. Dot click + keyboard ArrowLeft/ArrowRight/Home/End navigate & rove focus across dots.
    harness.click_node(DOT_IDS[1]);
    assert_eq!(harness.app().carousel.active_index(), 1);
    assert_eq!(harness.semantics().unwrap().focused, Some(DOT_IDS[1]));

    harness.press_key(Key::ArrowRight);
    assert_eq!(harness.app().carousel.active_index(), 2);
    assert_eq!(harness.semantics().unwrap().focused, Some(DOT_IDS[2]));

    harness.press_key(Key::End);
    assert_eq!(harness.app().carousel.active_index(), 3);
    assert_eq!(harness.semantics().unwrap().focused, Some(DOT_IDS[3]));

    harness.press_key(Key::Home);
    assert_eq!(harness.app().carousel.active_index(), 0);
    assert_eq!(harness.semantics().unwrap().focused, Some(DOT_IDS[0]));

    harness.press_key(Key::ArrowLeft);
    assert_eq!(harness.app().carousel.active_index(), 3);
    assert_eq!(harness.semantics().unwrap().focused, Some(DOT_IDS[3]));
    assert!(audit_semantics_tree(&harness.semantics().unwrap()).is_empty());

    // The static slide panel follows the selected picker in the keyboard order.
    harness.press_key(Key::Tab);
    assert_eq!(harness.semantics().unwrap().focused, Some(ID_PANEL));
    assert!(
        harness
            .semantics()
            .unwrap()
            .find(ID_PANEL)
            .unwrap()
            .focusable
    );
    assert!(!harness.app().carousel.is_autoplay_running());
    harness.press_key_with(
        Key::Tab,
        Modifiers {
            shift: true,
            ..Default::default()
        },
    );
    assert_eq!(harness.semantics().unwrap().focused, Some(DOT_IDS[3]));

    // Leaving keyboard focus keeps rotation stopped until an explicit restart.
    harness.leave_pointer();
    harness.pointer_down(Point { x: 2.0, y: 2.0 });
    harness.pointer_up(Point { x: 2.0, y: 2.0 });
    assert!(!harness.app().carousel.is_autoplay_running());
    harness.semantic_action(ID_PAUSE, SemanticAction::Click);
    assert!(harness.app().carousel.is_autoplay_running());

    // 7. Reduced motion (WCAG 2.3.3) halts autoplay cleanly.
    harness.set_preferences(UserPreferences {
        motion: MotionPreference::Reduce,
        ..UserPreferences::default()
    });
    assert!(harness.app().carousel.is_reduced_motion());
    assert!(!harness.app().carousel.is_autoplay_running());
    harness.advance_time(8_000);
    assert_eq!(harness.app().carousel.active_index(), 3);

    harness.set_preferences(UserPreferences::default());
    assert!(!harness.app().carousel.is_reduced_motion());
    assert!(harness.app().carousel.is_autoplay_running());

    // 8. WindowFocused(false) cancels autoplay timer.
    harness
        .cx_mut()
        .open_window(WindowId(2), WindowConfig::new("Other", 120.0, 120.0));
    harness.wake(0);
    harness.focus_window(WindowId::PRIMARY);
    harness.focus_window(WindowId(2));
    harness.advance_time(8_000);
    assert_eq!(harness.app().carousel.active_index(), 3);
    harness.focus_window(WindowId::PRIMARY);
    harness.close_window(WindowId(2));

    // 9. Fractional scales [1.0, 1.25, 1.5, 2.0] paint cleanly without ARIA violations or title clipping.
    let mut engine = TextEngine::new();
    for scale in [1.0_f32, 1.25, 1.5, 2.0] {
        let mut scaled = TestHarness::new(
            CarouselHarnessApp::new(true).with_tokens(GeistTokens::geist_dark()),
            vp,
        );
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

        for label in [
            "Release highlights",
            "Zero-dependency behavior core",
            "Slide 1 of 4 · Auto-rotating",
        ] {
            let (rect, text, style, align) = scene
                .commands()
                .iter()
                .find_map(|cmd| match cmd {
                    DrawCmd::DrawText {
                        rect,
                        text,
                        style,
                        align,
                    } if text.as_ref() == label => Some((*rect, text.as_ref(), *style, *align)),
                    _ => None,
                })
                .unwrap_or_else(|| panic!("missing `{label}` at scale={scale}"));
            let full_rect = Rect {
                width: rect.width + 80.0,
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
                "`{label}` clipped at scale={scale}"
            );
        }
    }
}
