use std::borrow::Cow;

use uicraft::prelude::*;
use uicraft_components::{
    resizable::{
        RESIZABLE_OVERLAY_HIT_SIZE, ResizableMetrics, ResizableRenderConfig, mount_resizable,
        resizable_container_style, resizable_cursor, resizable_handle_part, resizable_handle_style,
        resizable_metrics, resizable_overlay_handle_at, resizable_overlay_handle_part,
        resizable_pane_style, resizable_split_handle_part,
    },
    tokens::GeistTokens,
};

const ID_LABEL: NodeId = NodeId(100);
const ID_GROUP: NodeId = NodeId(101);
const ID_PRIMARY: NodeId = NodeId(102);
const ID_HANDLE: NodeId = NodeId(103);
const ID_SECONDARY: NodeId = NodeId(104);

fn assert_overlay_divider_stays_opaque(mut render: impl FnMut(&Scene, f64) -> Vec<u8>) {
    let tokens = GeistTokens::default();
    let viewport = Size {
        width: 90.0,
        height: 90.0,
    };
    for orientation in [Orientation::Horizontal, Orientation::Vertical] {
        let split = Resizable::new(ID_HANDLE, orientation, 10.0, 70.0, 30.0, 10.0)
            .with_controls(ID_PRIMARY);
        for scale in [0.75_f32, 1.0, 1.25, 1.33, 1.5, 2.0].map(f64::from) {
            for position in [30.0, 30.2, 30.5, 30.8, 31.2] {
                let seam = match orientation {
                    Orientation::Horizontal => Point {
                        x: position,
                        y: 10.0,
                    },
                    Orientation::Vertical => Point {
                        x: 10.0,
                        y: position,
                    },
                };
                let (mut handle, bounds) =
                    resizable_overlay_handle_at(&split, seam, 60.0, 8.0, "Resize pane", &tokens);
                handle.state = handle.state.with_flag(PartStateFlags::PRESSED, true);
                let mut tree = UnstyledTree::default();
                tree.add_overlay(
                    PartSpec::new(ID_PRIMARY).semantics(SemanticsNode::new(
                        ID_PRIMARY,
                        Role::Region,
                        "Pane",
                    )),
                    Rect {
                        width: 30.0,
                        height: 30.0,
                        ..Rect::default()
                    },
                );
                tree.add_overlay(handle, bounds);
                tree.compute_layout(viewport);
                assert!(audit_semantics_tree(&tree.semantics_tree()).is_empty());

                let mut scene = Scene::new();
                let mut cx = PaintCx::new_with_scale(viewport, &mut scene, scale);
                cx.clear(0, 0, 0);
                tree.paint(&mut cx, None);
                let pixels = render(&scene, scale);
                let axis = (position * scale).round() as usize - 1;
                let center = (40.0 * scale).round() as usize;
                for cross in axis - 2..=axis + 2 {
                    let (x, y) = match orientation {
                        Orientation::Horizontal => (cross, center),
                        Orientation::Vertical => (center, cross),
                    };
                    let index = (y * 192 + x) * 4;
                    let color = if cross == axis {
                        tokens.ring
                    } else {
                        Color::from_rgb8(0, 0, 0)
                    };
                    assert_eq!(
                        &pixels[index..index + 4],
                        &[color.r, color.g, color.b, color.a],
                        "{orientation:?} at scale {scale}, seam {position}, pixel {cross}",
                    );
                }
            }
        }
    }
}

#[test]
fn overlay_divider_stays_one_opaque_pixel_on_both_renderers() {
    let mut text = TextEngine::new();
    let mut cpu = uicraft::runtime::SoftwareRenderer::new(192, 192).unwrap();
    assert_overlay_divider_stays_opaque(|scene, scale| {
        cpu.render_scene(scene, &mut text, scale);
        cpu.pixmap().data().to_vec()
    });

    let mut gpu = match uicraft::runtime::GpuOffscreenRenderer::try_new(192, 192) {
        Ok(renderer) => renderer,
        Err(reason) => {
            eprintln!("GPU splitter test skipped: {reason}");
            return;
        }
    };
    eprintln!("Splitter GPU: {}", gpu.adapter_name());
    assert_overlay_divider_stays_opaque(|scene, scale| {
        gpu.render_scene(scene, &mut text, scale);
        gpu.readback_rgba()
    });
}

const CORNER_ZOOMS: [f64; 16] = [
    0.5, 0.67, 0.75, 0.8, 0.9, 1.0, 1.1, 1.2, 1.25, 1.33, 1.5, 1.75, 2.0, 2.5, 3.0, 4.0,
];
// Each pair is a requested radius and stroke width in logical pixels.
const CORNER_STYLES: [(f32, f32); 12] = [
    (0.0, 1.0),
    (0.25, 0.5),
    (1.0, 1.0),
    (2.5, 0.75),
    (4.0, 1.5),
    (6.0, 2.0),
    (8.0, 1.0),
    (12.0, 2.5),
    (16.0, 3.0),
    (24.0, 0.0),
    (32.0, 4.0),
    (999.0, 6.0),
];
const TILE_W: usize = 176;
const TILE_H: usize = 128;
const ATLAS_W: usize = TILE_W * 4;
const ATLAS_H: usize = TILE_H * 3;
const CANVAS: Color = Color::from_rgb8(9, 13, 17);
const FRAME: Color = Color::from_rgb8(106, 148, 231);
const PRIMARY: Color = Color::from_rgb8(239, 29, 49);
const SECONDARY: Color = Color::from_rgb8(31, 231, 59);

fn corner_case(index: usize, scale: f64) -> (Rect, Rect, Orientation, bool) {
    let viewport = Rect {
        x: (index % 4 * TILE_W) as f64 / scale + 0.375,
        y: (index / 4 * TILE_H) as f64 / scale + 0.625,
        width: (TILE_W - 4) as f64 / scale,
        height: (TILE_H - 4) as f64 / scale,
    };
    let (width, height) = match index {
        9 => (24.25, 24.25),  // Borderless circular shape.
        11 => (11.25, 8.375), // The thick stroke fills the shape.
        _ => (35.6, 20.45),
    };
    let bounds = Rect {
        x: 2.35,
        y: 3.45,
        width,
        height,
    };
    let orientation = if index.is_multiple_of(2) {
        Orientation::Horizontal
    } else {
        Orientation::Vertical
    };
    (viewport, bounds, orientation, matches!(index, 5 | 8))
}

fn corner_scene(scale: f64) -> Scene {
    let viewport = Size {
        width: ATLAS_W as f64 / scale,
        height: ATLAS_H as f64 / scale,
    };
    let mut tree = UnstyledTree::default();
    tree.begin_frame(Default::default(), None);
    for (index, (radius, stroke)) in CORNER_STYLES.into_iter().enumerate() {
        let (tile, bounds, orientation, collapsed) = corner_case(index, scale);
        let sheet = StyleSheet::from_toml(&format!(
            "[parts.resizable.base]\nbg = \"#2a2c30\"\nborder_color = \"#6a94e7\"\nborder_width = {stroke:.3}\nradius = {radius:.3}"
        )).unwrap();
        let tokens = GeistTokens::from_sheet(&sheet);
        let id = 100 + index as u64 * 4;
        let config = ResizableRenderConfig::new(NodeId(id), NodeId(id + 1), NodeId(id + 2))
            .with_scale_factor(scale);
        tree.with_overlay_viewport(tile, |tree, _| {
            let available = config.available_size(tree, bounds, orientation, &tokens);
            let mut split =
                Resizable::new(NodeId(id + 3), orientation, 0.0, 40.0, available * 0.5, 2.0);
            if collapsed {
                let _ = split.toggle_collapse();
            }
            mount_resizable(
                tree,
                &split,
                bounds,
                &config,
                &tokens,
                |cx, rect| cx.fill_rounded_rect(rect, 0.0, PRIMARY),
                |cx, rect| cx.fill_rounded_rect(rect, 0.0, SECONDARY),
            );
        });
    }
    tree.compute_layout(viewport);
    assert!(audit_semantics_tree(&tree.semantics_tree()).is_empty());
    let mut scene = Scene::new();
    let mut cx = PaintCx::new_with_scale(viewport, &mut scene, scale);
    cx.clear(CANVAS.r, CANVAS.g, CANVAS.b);
    tree.paint(&mut cx, None);
    scene
}

fn corner_distance(x: f64, y: f64, half_w: f64, half_h: f64, radius: f64) -> f64 {
    let dx = x.abs() - (half_w - radius);
    let dy = y.abs() - (half_h - radius);
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius
}

fn assert_corner_pixels(pixels: &[u8], scale: f64) {
    for (index, (radius, stroke)) in CORNER_STYLES.into_iter().enumerate() {
        let (tile, bounds, orientation, collapsed) = corner_case(index, scale);
        let left = (tile.x + bounds.x) * scale;
        let top = (tile.y + bounds.y) * scale;
        let right = left + bounds.width * scale;
        let bottom = top + bounds.height * scale;
        let (left, top, right, bottom, stroke) = if stroke > 0.0 {
            (
                left.round(),
                top.round(),
                right.round(),
                bottom.round(),
                (f64::from(stroke) * scale).floor().max(1.0),
            )
        } else {
            (left, top, right, bottom, 0.0)
        };
        let half_w = (right - left) / 2.0;
        let half_h = (bottom - top) / 2.0;
        let radius = (f64::from(radius) * scale).min(half_w.min(half_h));
        let tile_x = index % 4 * TILE_W;
        let tile_y = index / 4 * TILE_H;
        let mut antialiased_corners = 0;
        for y in tile_y..tile_y + TILE_H {
            for x in tile_x..tile_x + TILE_W {
                let dx = x as f64 + 0.5 - left - half_w;
                let dy = y as f64 + 0.5 - top - half_h;
                let outer = corner_distance(dx, dy, half_w, half_h, radius);
                let inner = if stroke < half_w.min(half_h) {
                    corner_distance(
                        dx,
                        dy,
                        half_w - stroke,
                        half_h - stroke,
                        (radius - stroke).max(0.0),
                    )
                } else {
                    f64::INFINITY
                };
                let axis = match orientation {
                    Orientation::Horizontal => dx,
                    Orientation::Vertical => dy,
                };
                let straight = dx.abs() + 0.5 <= half_w - radius.max(stroke)
                    || dy.abs() + 0.5 <= half_h - radius.max(stroke);
                let offset = (y * ATLAS_W + x) * 4;
                let pixel = &pixels[offset..offset + 4];
                if stroke > 0.0 && !straight {
                    // Pixels well inside the stroke must retain its color even on a 1 px arc.
                    if outer < -0.25 && inner > 0.25 {
                        assert!(
                            pixel[2] >= 100,
                            "missing arc at zoom={scale}, case={index}, pixel=({x},{y})"
                        );
                    }
                    if outer.abs() < 0.75 && (80..FRAME.b).contains(&pixel[2]) {
                        antialiased_corners += 1;
                    }
                }
                let expected = if outer > 0.8 {
                    Some(CANVAS)
                } else if stroke > 0.0
                    && ((outer < -0.8 && inner > 0.8) || (straight && outer < 0.0 && inner > 0.0))
                {
                    Some(FRAME)
                } else if inner < -1.2 && axis.abs() > 1.5 {
                    Some(if collapsed || axis > 0.0 {
                        SECONDARY
                    } else {
                        PRIMARY
                    })
                } else {
                    None
                };
                if let Some(color) = expected {
                    assert_eq!(
                        pixel,
                        &[color.r, color.g, color.b, color.a],
                        "zoom={scale}, case={index}, radius={radius}, stroke={stroke}, pixel=({x},{y})"
                    );
                }
            }
        }
        if radius >= 3.0 && stroke > 0.0 {
            assert!(
                antialiased_corners > 0,
                "unsmoothed corner at zoom={scale}, case={index}"
            );
        }
    }
}

#[test]
fn resizable_frame_and_pane_clips_share_corners_on_cpu_and_gpu() {
    let mut text = TextEngine::new();
    let mut cpu = uicraft::runtime::SoftwareRenderer::new(ATLAS_W as u32, ATLAS_H as u32).unwrap();
    let mut gpu = uicraft::runtime::GpuOffscreenRenderer::try_new(ATLAS_W as u32, ATLAS_H as u32)
        .map_err(|reason| eprintln!("GPU corner matrix skipped: {reason}"))
        .ok();
    if let Some(renderer) = &gpu {
        eprintln!("Resizable corners GPU: {}", renderer.adapter_name());
    }
    for scale in CORNER_ZOOMS {
        let scale = f64::from(scale as f32);
        let scene = corner_scene(scale);
        cpu.render_scene(&scene, &mut text, scale);
        assert_corner_pixels(cpu.pixmap().data(), scale);
        if let Some(renderer) = &mut gpu {
            renderer.render_scene(&scene, &mut text, scale);
            assert_corner_pixels(&renderer.readback_rgba(), scale);
        }
    }
}

struct ResizableHarnessApp {
    resizable: Resizable,
    tree: UnstyledTree,
    tokens: GeistTokens,
    bounds: Rect,
    metrics: ResizableMetrics,
    scale_factor: f64,
    hovered: Option<NodeId>,
    focused: Option<NodeId>,
}

impl ResizableHarnessApp {
    fn new(orientation: Orientation) -> Self {
        let tokens = GeistTokens::default();
        let bounds = Rect {
            x: 16.0,
            y: 44.0,
            width: 520.0,
            height: 260.0,
        };
        let resizable = Resizable::new(ID_HANDLE, orientation, 100.0, 340.0, 200.0, 15.0)
            .with_controls(ID_PRIMARY);
        let metrics = resizable_metrics(bounds, &resizable);
        Self {
            resizable,
            tree: UnstyledTree::default(),
            tokens,
            bounds,
            metrics,
            scale_factor: 1.0,
            hovered: None,
            focused: None,
        }
    }

    fn with_tokens(mut self, tokens: GeistTokens) -> Self {
        self.tokens = tokens;
        self
    }

    fn sync_focus(&mut self, target: Option<NodeId>) {
        self.focused = target;
        self.resizable.sync_focus(target == Some(ID_HANDLE));
        self.tree.set_focused(target);
    }
}

impl App for ResizableHarnessApp {
    fn layout(&mut self, viewport: Size) {
        self.tree.begin_frame(Default::default(), self.focused);
        let label_style = self.tokens.control_text(self.tokens.fg);
        self.tree.add_overlay(
            PartSpec::new(ID_LABEL)
                .z_index(1)
                .semantics(SemanticsNode::new(ID_LABEL, Role::Label, "Workspace split"))
                .render_slot(move |cx, r, _| {
                    cx.draw_text_left_cow(r, "Workspace split", label_style);
                }),
            Rect {
                x: self.bounds.x,
                y: 16.0,
                width: self.bounds.width,
                height: f64::from(self.tokens.line_height),
            },
        );
        let t = self.tokens.clone();
        let config = ResizableRenderConfig::new(ID_GROUP, ID_PRIMARY, ID_SECONDARY)
            .with_container_label("Workspace split")
            .with_labelled_by(Some(ID_LABEL))
            .with_primary_label("Inspector")
            .with_secondary_label("Canvas")
            .with_handle_label("Resize inspector")
            .with_scale_factor(self.scale_factor);
        let size_px = self.resizable.primary_size().round() as i64;
        self.metrics = mount_resizable(
            &mut self.tree,
            &self.resizable,
            self.bounds,
            &config,
            &self.tokens,
            move |cx, rect| {
                let title_style = TextStyle::new(t.font_size, GeistTokens::rgb(t.fg))
                    .weight(600)
                    .overflow(TextOverflow::Ellipsis);
                let sub_style = TextStyle {
                    overflow: TextOverflow::Ellipsis,
                    ..t.control_text(t.fg_muted)
                };
                let pad = f64::from(t.pad_x);
                let lh = f64::from(t.line_height);
                let w = (rect.width - pad * 2.0).max(0.0);
                if w > 0.0 {
                    cx.draw_text_left_cow(
                        Rect {
                            x: rect.x + pad,
                            y: rect.y + pad,
                            width: w,
                            height: lh,
                        },
                        "Inspector",
                        title_style,
                    );
                    cx.draw_text_left_cow(
                        Rect {
                            x: rect.x + pad,
                            y: rect.y + pad + lh + 4.0,
                            width: w,
                            height: lh,
                        },
                        Cow::Owned(format!("{size_px} px")),
                        sub_style,
                    );
                }
            },
            {
                let t2 = self.tokens.clone();
                move |cx, rect| {
                    let title_style = TextStyle::new(t2.font_size, GeistTokens::rgb(t2.fg))
                        .weight(600)
                        .overflow(TextOverflow::Ellipsis);
                    let pad = f64::from(t2.pad_x);
                    let lh = f64::from(t2.line_height);
                    let w = (rect.width - pad * 2.0).max(0.0);
                    if w > 0.0 {
                        cx.draw_text_left_cow(
                            Rect {
                                x: rect.x + pad,
                                y: rect.y + pad,
                                width: w,
                                height: lh,
                            },
                            "Canvas",
                            title_style,
                        );
                    }
                }
            },
        );
        self.tree.compute_layout(viewport);
    }

    fn hit_test(&self, point: Point) -> Option<NodeId> {
        self.tree.hit_test(point)
    }

    fn cursor_for(&self, hovered: Option<NodeId>, _captured: bool) -> CursorIcon {
        if self.resizable.is_dragging() {
            resizable_cursor(self.resizable.orientation())
        } else {
            self.tree.cursor_for(hovered)
        }
    }

    fn on_window_pointer_left(&mut self, _: WindowId, cx: &mut RuntimeCx) {
        self.hovered = cx.hovered();
    }

    fn on_event(&mut self, event: InputEvent, cx: &mut RuntimeCx) {
        cx.apply_effects(&self.tree.on_input_event(&event));
        match &event {
            InputEvent::PointerMoved { target, .. } => {
                self.hovered = *target;
            }
            InputEvent::KeyDown {
                key: Key::Tab,
                modifiers,
                ..
            } if !modifiers.ctrl && !modifiers.alt && !modifiers.meta => {
                let next = match self.focused {
                    None => Some(ID_HANDLE),
                    Some(ID_HANDLE) => None,
                    _ => None,
                };
                self.sync_focus(next);
                cx.request_redraw();
                return;
            }
            _ => {}
        }

        let eff = self.resizable.handle_event(&event);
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
fn resizable_themes_keep_accessible_surfaces_and_shared_divider_states() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];
    let vp = Size {
        width: 560.0,
        height: 320.0,
    };

    for (theme, tokens) in themes {
        let container_style = resizable_container_style(&tokens);
        let container = container_style.resolve(&PartState::new());
        assert_eq!(container.radius, Some(tokens.radius_ctrl));
        let Some(Background::Solid(container_bg)) = container.background else {
            panic!("{theme} resizable container must have a solid background");
        };
        assert_eq!(container_bg, tokens.surface);
        assert_eq!(container.border_color, Some(tokens.border));
        assert_eq!(container.border_width, Some(1.0));

        let pane = resizable_pane_style(&tokens).resolve(&PartState::new());
        let Some(Background::Solid(pane_bg)) = pane.background else {
            panic!("{theme} resizable pane must have a solid background");
        };
        let (r, g, b) = pane.text_color.expect("pane text color");
        let pane_fg = Color::from_rgb8(r, g, b);
        assert!(
            meets_wcag(pane_fg, pane_bg, WcagLevel::AaNormal),
            "{theme} pane fg vs bg ({:.2}:1)",
            contrast_ratio(pane_fg, pane_bg)
        );

        let handle_fv = resizable_handle_style(&tokens)
            .resolve(&PartState::new().with_flag(PartStateFlags::FOCUS_VISIBLE, true));
        let ring = handle_fv.focus_ring_color.expect("handle focus ring color");
        assert_eq!(handle_fv.focus_ring_width, Some(2.0));
        assert_eq!(handle_fv.focus_ring_offset, Some(1.0));
        for (bg_name, bg) in [
            ("canvas", tokens.canvas),
            ("surface", tokens.surface),
            ("surface_elevated", tokens.surface_elevated),
        ] {
            assert!(
                meets_wcag(ring, bg, WcagLevel::UiComponent),
                "{theme} focus ring vs {bg_name} ({:.2}:1)",
                contrast_ratio(ring, bg)
            );
        }

        // The preview uses the same one-pixel, themed divider in each interaction state.
        let mut harness = TestHarness::new(
            ResizableHarnessApp::new(Orientation::Horizontal).with_tokens(tokens.clone()),
            vp,
        );
        let handle = harness.app().metrics.handle_rect;
        let center = Point {
            x: handle.x + handle.width * 0.5,
            y: handle.y + handle.height * 0.5,
        };
        let assert_line = |scene: &Scene, color| {
            let expected = Rect {
                x: center.x - 1.0,
                width: 1.0,
                ..handle
            };
            assert!(
                scene.commands().contains(&DrawCmd::FillRoundedRect {
                    rect: expected,
                    color,
                    radius: 0.0,
                }),
                "{theme} expected {color:?} hairline at {expected:?}"
            );
        };

        let rest_scene = harness.paint_window_scene(WindowId::PRIMARY).unwrap();
        assert_line(&rest_scene, tokens.border);

        harness.move_pointer(center);
        let hover_scene = harness.paint_window_scene(WindowId::PRIMARY).unwrap();
        assert_line(&hover_scene, tokens.border_hover);

        harness.leave_pointer();
        harness.press_key(Key::Tab);
        assert_eq!(harness.semantics().unwrap().focused, Some(ID_HANDLE));
        let focus_scene = harness.paint_window_scene(WindowId::PRIMARY).unwrap();
        assert_line(&focus_scene, tokens.border);
        assert!(
            focus_scene.commands().iter().any(|cmd| matches!(
                cmd,
                DrawCmd::StrokeRoundedRect { width, color, .. } if *width == 2.0 && *color == ring
            )),
            "{theme} focus-visible must paint handle focus ring"
        );

        harness.pointer_down(center);
        let drag_scene = harness.paint_window_scene(WindowId::PRIMARY).unwrap();
        assert_line(&drag_scene, tokens.ring);
        harness.pointer_up(center);
    }

    // TOML overrides for [parts.resizable], [parts.resizable_pane], and [parts.resizable_handle].
    let custom_sheet = StyleSheet::from_toml(
        r##"
        [parts.resizable.base]
        bg = "#121318"
        border_width = 1
        border_color = "#7a7a85"
        radius = 6

        [parts.resizable_pane.base]
        bg = "#171820"
        text_color = "#fafafa"

        [parts.resizable_handle.when.focus-visible]
        focus_ring_width = 3
        focus_ring_offset = 2
        focus_ring_color = "#f59e0b"
        "##,
    )
    .unwrap();
    let custom_tokens = GeistTokens::from_sheet(&custom_sheet);
    let custom_container = resizable_container_style(&custom_tokens).resolve(&PartState::new());
    assert_eq!(
        custom_container.background,
        Some(Background::Solid(Color::from_rgb8(0x12, 0x13, 0x18)))
    );
    assert_eq!(custom_container.radius, Some(6.0));
    let custom_pane = resizable_pane_style(&custom_tokens).resolve(&PartState::new());
    assert_eq!(
        custom_pane.background,
        Some(Background::Solid(Color::from_rgb8(0x17, 0x18, 0x20)))
    );
    let custom_handle = resizable_handle_style(&custom_tokens)
        .resolve(&PartState::new().with_flag(PartStateFlags::FOCUS_VISIBLE, true));
    assert_eq!(custom_handle.focus_ring_width, Some(3.0));
    assert_eq!(
        custom_handle.focus_ring_color,
        Some(Color::from_rgb8(0xf5, 0x9e, 0x0b))
    );
}

#[test]
fn mount_resizable_horizontal_supports_drag_escape_keyboard_semantic_actions_and_scales() {
    let vp = Size {
        width: 560.0,
        height: 320.0,
    };
    let mut harness = TestHarness::new(ResizableHarnessApp::new(Orientation::Horizontal), vp);

    // 1. Initial WAI-ARIA audit, Role::Group, Role::Region, Role::Splitter with controls & vertical divider orientation.
    let sem = harness.semantics().unwrap();
    assert!(audit_semantics_tree(&sem).is_empty());

    let group = sem.find(ID_GROUP).unwrap();
    assert_eq!(group.role, Role::Group);
    assert_eq!(group.labelled_by, [ID_LABEL]);
    assert_eq!(group.children, [ID_PRIMARY, ID_HANDLE, ID_SECONDARY]);

    let splitter = sem.find(ID_HANDLE).unwrap();
    assert_eq!(splitter.role, Role::Splitter);
    assert_eq!(splitter.controls, [ID_PRIMARY]);
    assert_eq!(splitter.orientation, Some(Orientation::Vertical));
    assert_eq!(splitter.value, Some(200.0));
    assert_eq!(splitter.range.unwrap().min, 0.0);
    assert_eq!(splitter.range.unwrap().max, 340.0);
    assert_eq!(splitter.value_text.as_deref(), Some("200 px"));

    // 2. Hover cursor is ColResize; drag resizes primary + secondary panes; Escape cancels & restores!
    let handle = harness.app().metrics.handle_rect;
    let center = Point {
        x: handle.x + handle.width * 0.5,
        y: handle.y + handle.height * 0.5,
    };
    harness.move_pointer(center);
    assert_eq!(
        harness.app().cursor_for(harness.cx().hovered(), false),
        CursorIcon::ColResize
    );
    harness.pointer_down(center);
    assert!(harness.is_pointer_captured());
    assert_eq!(harness.app().cursor_for(None, true), CursorIcon::ColResize);
    harness.move_pointer(Point {
        x: center.x + 80.0,
        y: center.y,
    });
    assert_eq!(harness.app().resizable.primary_size(), 280.0);
    assert_eq!(harness.app().metrics.primary_rect.width, 280.0);
    assert_eq!(
        harness.app().metrics.secondary_rect.width,
        harness.app().metrics.inner_rect.width - 280.0
    );
    assert_eq!(handle.width, RESIZABLE_OVERLAY_HIT_SIZE);

    // Escape during active drag cancels pointer capture and restores 200.0!
    harness.press_key(Key::Escape);
    assert!(!harness.is_pointer_captured());
    assert!(!harness.app().resizable.is_dragging());
    assert_eq!(harness.app().resizable.primary_size(), 200.0);

    // Drag to 260 and commit with pointer_up.
    let handle2 = harness.app().metrics.handle_rect;
    let c2 = Point {
        x: handle2.x + handle2.width * 0.5,
        y: handle2.y + handle2.height * 0.5,
    };
    harness.pointer_down(c2);
    harness.move_pointer(Point {
        x: c2.x + 60.0,
        y: c2.y,
    });
    harness.pointer_up(Point {
        x: c2.x + 60.0,
        y: c2.y,
    });
    assert!(!harness.is_pointer_captured());
    assert_eq!(harness.app().resizable.primary_size(), 260.0);

    // 3. WindowFocused(false) cancels active drag cleanly.
    let handle3 = harness.app().metrics.handle_rect;
    harness.pointer_down(Point {
        x: handle3.x + handle3.width * 0.5,
        y: handle3.y + handle3.height * 0.5,
    });
    assert!(harness.is_pointer_captured());
    assert!(harness.app().resizable.is_dragging());
    harness
        .cx_mut()
        .open_window(WindowId(2), WindowConfig::new("Secondary", 120.0, 120.0));
    harness.wake(0);
    harness.focus_window(WindowId::PRIMARY);
    harness.focus_window(WindowId(2));
    assert!(!harness.is_pointer_captured());
    assert!(!harness.app().resizable.is_dragging());
    harness.focus_window(WindowId::PRIMARY);
    harness.close_window(WindowId(2));

    // 4. Keyboard arrows, Shift+Arrow, Home/End, Enter collapse & restore (both pass ARIA audit).
    harness.semantic_action(ID_HANDLE, SemanticAction::Focus);
    assert_eq!(harness.semantics().unwrap().focused, Some(ID_HANDLE));
    harness.press_key(Key::ArrowLeft);
    assert_eq!(harness.app().resizable.primary_size(), 245.0);
    harness.press_key(Key::ArrowRight);
    assert_eq!(harness.app().resizable.primary_size(), 260.0);
    harness.press_key_with(
        Key::ArrowLeft,
        Modifiers {
            shift: true,
            ..Default::default()
        },
    );
    assert_eq!(harness.app().resizable.primary_size(), 200.0);
    harness.press_key(Key::Home);
    assert_eq!(harness.app().resizable.primary_size(), 100.0);
    harness.press_key(Key::Enter);
    assert!(harness.app().resizable.is_collapsed());
    assert_eq!(harness.app().metrics.primary_rect.width, 0.0);
    let collapsed_sem = harness.semantics().unwrap();
    assert!(audit_semantics_tree(&collapsed_sem).is_empty());
    let splitter_col = collapsed_sem.find(ID_HANDLE).unwrap();
    assert_eq!(splitter_col.value, Some(0.0));
    assert_eq!(splitter_col.value_text.as_deref(), Some("Collapsed"));

    // Home from collapsed at min_size restores cleanly.
    harness.press_key(Key::Home);
    assert!(!harness.app().resizable.is_collapsed());
    assert_eq!(harness.app().resizable.primary_size(), 100.0);

    harness.press_key(Key::End);
    assert_eq!(harness.app().resizable.primary_size(), 340.0);
    harness.press_key(Key::Enter);
    assert!(harness.app().resizable.is_collapsed());
    harness.press_key(Key::Enter);
    assert!(!harness.app().resizable.is_collapsed());
    assert_eq!(harness.app().resizable.primary_size(), 340.0);

    // 5. SemanticAction::{Click, Increment, Decrement, SetValue}.
    harness.semantic_action(ID_HANDLE, SemanticAction::SetValue(200.0));
    assert_eq!(harness.app().resizable.primary_size(), 200.0);
    harness.semantic_action(ID_HANDLE, SemanticAction::Increment);
    assert_eq!(harness.app().resizable.primary_size(), 215.0);
    harness.semantic_action(ID_HANDLE, SemanticAction::Decrement);
    assert_eq!(harness.app().resizable.primary_size(), 200.0);
    harness.semantic_action(ID_HANDLE, SemanticAction::Click);
    assert!(harness.app().resizable.is_collapsed());
    harness.semantic_action(ID_HANDLE, SemanticAction::Click);
    assert!(!harness.app().resizable.is_collapsed());
    assert_eq!(harness.app().resizable.primary_size(), 200.0);
    assert!(audit_semantics_tree(&harness.semantics().unwrap()).is_empty());

    // 6. Fractional scales [1.0, 1.25, 1.5, 2.0] render cleanly without clipping or ARIA violations.
    let mut engine = TextEngine::new();
    for scale in [1.0_f32, 1.25, 1.5, 2.0] {
        let mut scaled = ResizableHarnessApp::new(Orientation::Horizontal);
        scaled.scale_factor = f64::from(scale);
        scaled.layout(vp);
        let mut scene = Scene::new();
        scaled.paint(&mut PaintCx::new_with_scale(
            vp,
            &mut scene,
            f64::from(scale),
        ));
        assert!(audit_semantics_tree(&scaled.semantics().unwrap()).is_empty());

        let mut renderer = uicraft::runtime::SoftwareRenderer::new(
            (vp.width * f64::from(scale)).round() as u32,
            (vp.height * f64::from(scale)).round() as u32,
        )
        .unwrap();
        renderer.render_scene(&scene, &mut engine, f64::from(scale));

        for label in ["Inspector", "Canvas"] {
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
            assert_eq!(
                engine.line_metrics(rect, text, style, align, scale).len(),
                1,
                "`{label}` wrapped at scale={scale}"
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
                "`{label}` clipped at scale={scale}"
            );
        }
    }
}

#[test]
fn mount_resizable_vertical_and_legacy_handle_builders_preserve_contracts() {
    let vp = Size {
        width: 560.0,
        height: 360.0,
    };
    let mut harness = TestHarness::new(ResizableHarnessApp::new(Orientation::Vertical), vp);
    harness.app_mut().resizable =
        Resizable::new(ID_HANDLE, Orientation::Vertical, 80.0, 220.0, 140.0, 10.0)
            .with_controls(ID_PRIMARY);
    harness.app_mut().layout(vp);

    let sem = harness.semantics().unwrap();
    assert!(audit_semantics_tree(&sem).is_empty());
    let splitter = sem.find(ID_HANDLE).unwrap();
    // Vertical split uses a Horizontal separator line per WAI-ARIA 1.2!
    assert_eq!(splitter.orientation, Some(Orientation::Horizontal));
    assert_eq!(splitter.controls, [ID_PRIMARY]);

    let handle = harness.app().metrics.handle_rect;
    let center = Point {
        x: handle.x + handle.width * 0.5,
        y: handle.y + handle.height * 0.5,
    };
    harness.move_pointer(center);
    assert_eq!(
        harness.app().cursor_for(harness.cx().hovered(), false),
        CursorIcon::RowResize
    );
    harness.pointer_down(center);
    harness.move_pointer(Point {
        x: center.x,
        y: center.y + 30.0,
    });
    harness.pointer_up(Point {
        x: center.x,
        y: center.y + 30.0,
    });
    assert_eq!(harness.app().resizable.primary_size(), 170.0);

    harness.semantic_action(ID_HANDLE, SemanticAction::Focus);
    harness.press_key(Key::ArrowUp);
    assert_eq!(harness.app().resizable.primary_size(), 160.0);
    harness.press_key(Key::ArrowDown);
    assert_eq!(harness.app().resizable.primary_size(), 170.0);

    // Legacy builders: resizable_handle_part, resizable_split_handle_part, resizable_overlay_handle_part.
    let tokens = GeistTokens::default();
    let v_res = Resizable::new(NodeId(50), Orientation::Vertical, 80.0, 220.0, 120.0, 10.0);
    let legacy_v = resizable_handle_part(
        &v_res,
        NodeId(50),
        "Split",
        taffy::Style::default(),
        &tokens,
    );
    assert_eq!(legacy_v.cursor, Some(CursorIcon::RowResize));
    assert!(legacy_v.interactive);

    let disabled_res = v_res.clone().with_disabled(true);
    let disabled_part = resizable_split_handle_part(
        &disabled_res,
        NodeId(50),
        Orientation::Vertical,
        200.0,
        "Split",
        &tokens,
    );
    assert_eq!(disabled_part.cursor, Some(CursorIcon::Default));
    assert!(!disabled_part.interactive);
    assert!(disabled_part.state.is_disabled());

    let overlay_part = resizable_overlay_handle_part(
        &v_res,
        NodeId(51),
        Orientation::Horizontal,
        220.0,
        300.0,
        "Overlay split",
        &tokens,
    );
    assert_eq!(overlay_part.z_index, 10);
    assert_eq!(overlay_part.cursor, Some(CursorIcon::ColResize));
}
