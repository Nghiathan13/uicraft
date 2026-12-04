use std::borrow::Cow;

use uicraft::prelude::*;
use uicraft_components::{
    data_grid::{
        DATA_GRID_SCROLLBAR_MIN_THUMB, DataGridCellOverflow, DataGridMetrics, DataGridRenderConfig,
        data_grid_cell_part, data_grid_cell_style, data_grid_column_header_part,
        data_grid_container_style, data_grid_header_style, data_grid_metrics,
        data_grid_resize_handle_part, data_grid_sortable_column_header_parts, mount_data_grid,
        paint_data_grid_dividers,
    },
    tokens::GeistTokens,
};

const ID_GRID: NodeId = NodeId(100);
const ID_HEADER_ROW: NodeId = NodeId(101);
const ID_SCROLLBAR: NodeId = NodeId(102);
const ID_HORIZONTAL_SCROLLBAR: NodeId = NodeId(103);
const COL_IDS: [NodeId; 3] = [NodeId(110), NodeId(111), NodeId(112)];
const RESIZE_IDS: [NodeId; 3] = [NodeId(120), NodeId(121), NodeId(122)];
const ROW_BASE: u64 = 1_000;
const CELL_BASE: u64 = 10_000;
const ROW_COUNT: usize = 200;
const LONG_SERVICE_NAME: &str = "gateway monitor cluster policy status";

fn row_id(row: usize) -> NodeId {
    NodeId(ROW_BASE + row as u64)
}

fn cell_id(row: usize, col: usize) -> NodeId {
    NodeId(CELL_BASE + (row * 3 + col) as u64)
}

fn cell_from_id(id: NodeId) -> Option<DataGridCellCoord> {
    let idx = id.0.checked_sub(CELL_BASE)? as usize;
    let row = idx / 3;
    let col = idx % 3;
    (row < ROW_COUNT).then_some(DataGridCellCoord { row, col })
}

fn color_from_rgb((r, g, b): (u8, u8, u8)) -> Color {
    Color::from_rgb8(r, g, b)
}

#[test]
fn data_grid_can_opt_passive_headers_and_body_cells_into_document_text_selection() {
    let app = DataGridHarnessApp::new(1.25);
    let mut columns = app.grid.columns().to_vec();
    columns[2].sortable = false;
    let grid = DataGrid::new(
        ID_GRID,
        ID_HEADER_ROW,
        columns,
        ROW_COUNT,
        app.grid.row_height(),
        Size {
            width: app.metrics.body_rect.width,
            height: app.metrics.body_rect.height,
        },
        SelectionMode::Multiple,
    );
    let viewport = Size {
        width: 500.0,
        height: 300.0,
    };
    let first = cell_id(0, 0);
    let last = cell_id(0, 2);
    let mut tree = UnstyledTree::default();
    for enabled in [false, true] {
        tree.begin_frame(Default::default(), None);
        let config = DataGridRenderConfig::new("Services table")
            .with_scale_factor(app.scale_factor)
            .with_selectable_text(enabled);
        mount_data_grid(
            &mut tree,
            &grid,
            app.bounds,
            &config,
            row_id,
            cell_id,
            |_, col| Cow::Borrowed(["Service", "Region", "Latency"][col]),
            &app.tokens,
        );
        tree.compute_layout(viewport);
        tree.prepare_text_parts(&mut TextEngine::new(), app.scale_factor as f32);
        assert!(audit_semantics_tree(&tree.semantics_tree()).is_empty());
        assert!(tree.selectable_text(COL_IDS[0]).is_none());
        assert_eq!(
            tree.selectable_text(COL_IDS[2]),
            enabled.then_some("Latency")
        );
        assert_eq!(tree.selectable_text(first), enabled.then_some("Service"));
        assert_eq!(
            tree.cursor_for(Some(first)),
            if enabled {
                CursorIcon::Text
            } else {
                CursorIcon::Pointer
            }
        );
        assert_ne!(tree.cursor_for(Some(RESIZE_IDS[0])), CursorIcon::Text);
    }
    let start = tree.bounds_of(first).unwrap();
    let finish = tree.bounds_of(last).unwrap();
    let start = Point {
        x: start.x + 9.0,
        y: start.y + start.height * 0.5,
    };
    let finish = Point {
        x: finish.x + finish.width - 9.0,
        y: finish.y + finish.height * 0.5,
    };
    let mut selection = SelectableText::new(PlatformProfile::WindowsLinux);
    let now = Timestamp(0);
    for event in [
        InputEvent::PointerDown {
            position: start,
            button: PointerButton::Primary,
            target: Some(first),
        },
        InputEvent::PointerMoved {
            position: finish,
            target: Some(first),
        },
        InputEvent::PointerUp {
            position: finish,
            button: PointerButton::Primary,
            target: Some(first),
        },
    ] {
        selection.handle_event(&event, &tree, now);
    }
    assert!(
        selection
            .handle_event(
                &InputEvent::KeyDown {
                    key: Key::Character("c".into()),
                    modifiers: Modifiers {
                        ctrl: true,
                        ..Default::default()
                    },
                    repeat: false,
                },
                &tree,
                now
            )
            .contains(&Effect::CopyToClipboard("Service\tRegion\tLatency".into()))
    );
}

struct DataGridHarnessApp {
    grid: DataGrid,
    tree: UnstyledTree,
    tokens: GeistTokens,
    bounds: Rect,
    metrics: DataGridMetrics,
    hovered: Option<NodeId>,
    focused: Option<NodeId>,
    scrollbar_dragging: bool,
    scrollbar_grab_y: f64,
    scale_factor: f64,
}

impl DataGridHarnessApp {
    fn new(scale_factor: f64) -> Self {
        let tokens = GeistTokens::default();
        let bounds = Rect {
            x: 16.0,
            y: 16.0,
            width: 460.0,
            height: 226.0,
        };
        let metrics = data_grid_metrics(bounds, None, &tokens);
        let cols = vec![
            DataGridColumn::new(COL_IDS[0], "Service", 160.0)
                .with_resize_handle(RESIZE_IDS[0])
                .with_width_bounds(80.0, 260.0),
            DataGridColumn::new(COL_IDS[1], "Region", 140.0)
                .with_resize_handle(RESIZE_IDS[1])
                .with_width_bounds(70.0, 240.0),
            DataGridColumn::new(COL_IDS[2], "Latency", 120.0)
                .with_resize_handle(RESIZE_IDS[2])
                .with_width_bounds(70.0, 220.0),
        ];
        let grid = DataGrid::new(
            ID_GRID,
            ID_HEADER_ROW,
            cols,
            ROW_COUNT,
            f64::from(tokens.ctrl_height),
            Size {
                width: metrics.body_rect.width,
                height: metrics.body_rect.height,
            },
            SelectionMode::Multiple,
        );
        Self {
            grid,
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

impl App for DataGridHarnessApp {
    fn layout(&mut self, viewport: Size) {
        self.tree.begin_frame(Default::default(), self.focused);
        self.metrics = data_grid_metrics(self.bounds, None, &self.tokens);
        self.grid.set_viewport(Size {
            width: self.metrics.body_rect.width,
            height: self.metrics.body_rect.height,
        });
        let config = DataGridRenderConfig::new("Services table")
            .with_scrollbar(Some(ID_SCROLLBAR), self.scrollbar_dragging)
            .with_horizontal_scrollbar(Some(ID_HORIZONTAL_SCROLLBAR), false)
            .with_scale_factor(self.scale_factor)
            .with_focused_node(self.focused);
        self.metrics = mount_data_grid(
            &mut self.tree,
            &self.grid,
            self.bounds,
            &config,
            row_id,
            cell_id,
            |row, col| match col {
                0 if row == 0 => Cow::Borrowed(LONG_SERVICE_NAME),
                0 => Cow::Owned(format!("svc-{row:03}")),
                1 => Cow::Borrowed(if row % 2 == 0 {
                    "us-east-1"
                } else {
                    "eu-west-1"
                }),
                _ => Cow::Owned(format!("{} ms", 12 + (row * 7) % 90)),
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
        } else if self.grid.is_resizing() {
            CursorIcon::ColResize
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
                    let eff = self.grid.scroll_vertical_thumb_to(
                        top,
                        track.height,
                        DATA_GRID_SCROLLBAR_MIN_THUMB,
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
                if self.focused.is_none() {
                    let first_header = COL_IDS[0];
                    self.grid.set_focused_header(Some(first_header));
                    self.sync_focus(Some(first_header));
                    cx.request_redraw();
                } else if self.grid.focused_header().is_some() {
                    self.grid.set_focused_header(None);
                    let cell = self
                        .grid
                        .focused_cell()
                        .unwrap_or(DataGridCellCoord { row: 0, col: 0 });
                    self.sync_focus(Some(cell_id(cell.row, cell.col)));
                    cx.request_redraw();
                } else {
                    self.sync_focus(None);
                    cx.request_redraw();
                }
                return;
            }
            InputEvent::WindowFocused(false) => {
                self.scrollbar_dragging = false;
            }
            _ => {}
        }

        let body_h = self.metrics.body_rect.height;
        let eff = self
            .grid
            .handle_event_with_cells(&event, body_h, cell_from_id);
        cx.apply_effects(&eff);
        if let Some(target) = eff.iter().rev().find_map(|e| match e {
            Effect::SetFocus(id) => Some(*id),
            _ => None,
        }) {
            self.sync_focus(Some(target));
        } else if self.grid.focused_header().is_none()
            && self
                .focused
                .is_some_and(|id| COL_IDS.contains(&id) || cell_from_id(id).is_some())
            && let Some(cell) = self.grid.focused_cell()
        {
            self.sync_focus(Some(cell_id(cell.row, cell.col)));
        }
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        let canvas = self.tokens.canvas;
        cx.clear(canvas.r, canvas.g, canvas.b);
        self.tree.paint(cx, self.hovered);
    }

    fn semantics(&self) -> Option<SemanticsTree> {
        Some(self.tree.semantics_tree())
    }
}

#[test]
fn data_grid_wrap_shows_only_complete_lines_when_a_column_shrinks() {
    let viewport = Size {
        width: 640.0,
        height: 360.0,
    };
    let mut engine = TextEngine::new();
    for (row_height, expected_lines) in [(32.0, 1), (48.0, 2), (64.0, 3), (72.0, 3)] {
        let mut app = DataGridHarnessApp::new(1.0);
        app.grid = DataGrid::new(
            app.grid.id(),
            app.grid.header_row_id(),
            app.grid.columns().to_vec(),
            app.grid.total_rows(),
            row_height,
            app.grid.scroll_model().viewport(),
            app.grid.selection_mode(),
        );
        let mut harness = TestHarness::new(app, viewport);
        let body = harness.app().metrics.body_rect;
        let start = Point {
            x: body.x + 160.0,
            y: body.y + 16.0,
        };
        harness.pointer_down(start);
        let narrow = Point {
            x: start.x - 100.0,
            ..start
        };
        harness.move_pointer(narrow);
        assert!(harness.app().grid.is_column_dragging());
        assert_eq!(harness.app().grid.columns()[0].width, 80.0);

        let scene = harness.paint_window_scene(WindowId::PRIMARY).unwrap();
        let (rect, style, align) = scene
            .commands()
            .iter()
            .find_map(|command| match command {
                DrawCmd::DrawText {
                    rect,
                    text,
                    style,
                    align,
                } if text.as_ref() == LONG_SERVICE_NAME => Some((*rect, *style, *align)),
                _ => None,
            })
            .unwrap();
        for scale in [0.75, 1.0, 1.2, 1.25, 1.33, 1.5, 2.0] {
            let marker = engine.layout_single(rect, "…", style, align, scale).glyphs[0]
                .cache_key
                .glyph_id;
            let layout = engine.layout_single(rect, LONG_SERVICE_NAME, style, align, scale);
            let lines = layout.line_metrics(scale);
            assert_eq!(
                lines.len(),
                expected_lines,
                "height {row_height}, zoom {scale}"
            );
            assert_eq!(style.overflow, TextOverflow::Ellipsis);
            assert_eq!(layout.glyphs.last().unwrap().cache_key.glyph_id, marker);
            let last = lines.last().unwrap();
            assert!(f64::from(last.top + last.height) <= rect.height + 0.01);
        }
        harness.pointer_up(narrow);
        let semantics = harness.semantics().unwrap();
        assert_eq!(
            semantics.find(cell_id(0, 0)).unwrap().label,
            LONG_SERVICE_NAME
        );
        assert!(audit_semantics_tree(&semantics).is_empty());
    }
}

const FRAME_WIDTH: u32 = 544;
const FRAME_HEIGHT: u32 = 384;

fn assert_grid_corners_and_focus(mut render: impl FnMut(&Scene, f64) -> Vec<u8>) {
    let viewport = Size {
        width: 272.0,
        height: 192.0,
    };
    for scale in [0.75, 1.0, 1.25, 1.5, 1.75, 2.0] {
        let mut app = DataGridHarnessApp::new(scale);
        app.bounds = Rect {
            x: 20.27,
            y: 17.37,
            width: 226.35,
            height: 147.18,
        };
        app.tokens.radius_ctrl = 12.0;
        let outer = app.bounds;
        let container = data_grid_container_style(&app.tokens).resolve(&PartState::new());
        let frame_color = container.border_color.unwrap();
        let canvas = app.tokens.canvas;
        let focus_color = app.tokens.ring;
        let mut harness = TestHarness::new(app, viewport);

        harness.semantic_action(COL_IDS[2], SemanticAction::Focus);
        let metrics = harness.app().metrics;
        let header = harness.app().tree.bounds_of(COL_IDS[2]).unwrap();
        harness.move_pointer(Point {
            x: header.x + header.width * 0.5,
            y: header.y + 16.0,
        });
        let header_scene = harness.paint_window_scene(WindowId::PRIMARY).unwrap();
        let header_pixels = render(&header_scene, scale);

        let last_cell = cell_id(ROW_COUNT - 1, 2);
        harness.semantic_action(last_cell, SemanticAction::Focus);
        let sem = harness.semantics().unwrap();
        assert_eq!(sem.focused, Some(last_cell));
        assert!(audit_semantics_tree(&sem).is_empty());
        let vertical = sem.find(ID_SCROLLBAR).unwrap();
        let horizontal = sem.find(ID_HORIZONTAL_SCROLLBAR).unwrap();
        assert_eq!(horizontal.orientation, Some(Orientation::Horizontal));
        assert_eq!(vertical.orientation, Some(Orientation::Vertical));
        assert!(horizontal.bounds.x + horizontal.bounds.width < vertical.bounds.x);
        let offsets = harness.app().grid.scroll_offset();
        assert!(offsets.x > 0.0 && offsets.y > 0.0);
        assert_eq!(harness.app().tree.bounds_of(COL_IDS[2]), Some(header));
        let cell = harness.app().tree.bounds_of(last_cell).unwrap();
        let cell_scene = harness.paint_window_scene(WindowId::PRIMARY).unwrap();
        let cell_pixels = render(&cell_scene, scale);
        let edge = |value: f64| (value * scale).round() as usize;
        for (scene, target) in [(&header_scene, header), (&cell_scene, cell)] {
            let outline = scene
                .commands()
                .iter()
                .find_map(|cmd| match cmd {
                    DrawCmd::StrokeRoundedRect {
                        rect,
                        width: 2.0,
                        radius: 0.0,
                        color,
                    } if *color == focus_color => Some(*rect),
                    _ => None,
                })
                .unwrap();
            assert_eq!(
                [
                    edge(outline.x) - edge(target.x),
                    edge(outline.y) - edge(target.y),
                    edge(target.x + target.width) - edge(outline.x + outline.width),
                    edge(target.y + target.height) - edge(outline.y + outline.height),
                ],
                [edge(2.0); 4],
                "focus inset at zoom {scale}"
            );
            assert!(
                scene.commands().iter().any(|cmd| matches!(cmd,
                    DrawCmd::StrokeRoundedRect { width: 2.0, radius, color, .. }
                        if *color == focus_color && *radius > 0.0
                )),
                "focus must follow the frame curve at zoom {scale}"
            );
        }

        let left = edge(outer.x);
        let right = edge(outer.x + outer.width) - 1;
        let top = edge(outer.y);
        let bottom = edge(outer.y + outer.height) - 1;
        let center_x = (left + right) / 2;
        let center_y = (top + bottom) / 2;
        let rgba = |color: Color| [color.r, color.g, color.b, color.a];
        let pixel = |pixels: &[u8], x, y| {
            let i = (y * FRAME_WIDTH as usize + x) * 4;
            <[u8; 4]>::try_from(&pixels[i..i + 4]).unwrap()
        };
        for pixels in [&header_pixels, &cell_pixels] {
            for (x, y) in [(left, top), (right, top), (left, bottom), (right, bottom)] {
                assert_eq!(
                    pixel(pixels, x, y),
                    rgba(canvas),
                    "corner at {scale} ({x}, {y})"
                );
            }
            for (x, y) in [
                (center_x, top),
                (right, center_y),
                (left, center_y),
                (center_x, bottom),
            ] {
                assert_eq!(
                    pixel(pixels, x, y),
                    rgba(frame_color),
                    "frame at {scale} ({x}, {y})"
                );
            }
        }
        if scale == 2.0 {
            // Walk diagonally inward past both straight sides of the focus ring.
            // These pixels are covered only by the arc, not by clipping a square ring.
            let gap = 2 + 4 + 6; // Frame, focus inset, then distance into the arc in device pixels.
            assert_eq!(
                pixel(&header_pixels, right - gap, top + gap),
                rgba(focus_color),
            );
        }
        let blue_in = |pixels: &[u8], rect: Rect| {
            (edge(rect.y)..edge(rect.y + rect.height)).any(|y| {
                (edge(rect.x)..edge(rect.x + rect.width))
                    .any(|x| pixel(pixels, x, y) == rgba(focus_color))
            })
        };
        assert!(
            blue_in(&header_pixels, metrics.header_rect),
            "header focus at {scale}"
        );
        assert!(
            blue_in(&cell_pixels, metrics.body_rect),
            "body focus at {scale}"
        );
    }
}

#[test]
fn data_grid_keeps_its_frame_and_focus_on_cpu_across_fractional_zoom() {
    let mut renderer = uicraft::runtime::SoftwareRenderer::new(FRAME_WIDTH, FRAME_HEIGHT).unwrap();
    let mut text = TextEngine::new();
    assert_grid_corners_and_focus(|scene, scale| {
        renderer.render_scene(scene, &mut text, scale);
        renderer.pixmap().data().to_vec()
    });
}

#[test]
fn data_grid_keeps_its_frame_and_focus_on_gpu_across_fractional_zoom() {
    let mut renderer =
        match uicraft::runtime::GpuOffscreenRenderer::try_new(FRAME_WIDTH, FRAME_HEIGHT) {
            Ok(renderer) => renderer,
            Err(reason) => {
                eprintln!("GPU DataGrid tests skipped: {reason}");
                return;
            }
        };
    eprintln!("DataGrid GPU: {}", renderer.adapter_name());
    let mut text = TextEngine::new();
    assert_grid_corners_and_focus(|scene, scale| {
        renderer.render_scene(scene, &mut text, scale);
        renderer.readback_rgba()
    });
}

#[test]
fn data_grid_styles_meet_wcag_aa_contrast_across_all_themes_and_honor_overrides() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        let container = data_grid_container_style(&tokens).resolve(&PartState::new());
        assert_eq!(container.radius, Some(tokens.radius_ctrl));
        let Some(Background::Solid(container_bg)) = container.background else {
            panic!("{theme} data_grid container must have a solid background");
        };
        assert_eq!(container.border_color, Some(tokens.border));
        assert_eq!(container.border_width, Some(1.0));

        let header_style = data_grid_header_style(&tokens);
        assert_ne!(tokens.surface_elevated, container_bg, "{theme} header band");
        for (state, flags) in [
            ("resting", PartStateFlags::NONE),
            ("hover", PartStateFlags::HOVER),
            ("pressed", PartStateFlags::PRESSED),
            ("focus-visible", PartStateFlags::FOCUS_VISIBLE),
        ] {
            let resolved = header_style.resolve(&PartState::new().with_flag(flags, true));
            let bg = match resolved.background {
                Some(Background::Solid(c)) => c,
                _ => container_bg,
            };
            let expected_bg = if flags.contains(PartStateFlags::HOVER) {
                Some(Background::Solid(tokens.surface_hover))
            } else if flags.contains(PartStateFlags::PRESSED) {
                Some(Background::Solid(tokens.surface_pressed))
            } else {
                Some(Background::Solid(tokens.surface_elevated))
            };
            assert_eq!(resolved.background, expected_bg, "{theme} header {state}");
            let fg = color_from_rgb(resolved.text_color.expect("header text color"));
            assert!(
                meets_wcag(fg, bg, WcagLevel::AaNormal),
                "{theme} header {state} fg vs bg ({:.2}:1)",
                contrast_ratio(fg, bg)
            );
            if flags.contains(PartStateFlags::FOCUS_VISIBLE) {
                let ring = resolved.focus_ring_color.expect("header focus ring");
                assert_eq!(resolved.focus_ring_width, Some(2.0));
                assert_eq!(resolved.focus_ring_offset, Some(-2.0));
                assert!(
                    meets_wcag(ring, bg, WcagLevel::UiComponent),
                    "{theme} header ring vs bg ({:.2}:1)",
                    contrast_ratio(ring, bg)
                );
            }
        }

        for selected in [false, true] {
            let cell_style = data_grid_cell_style(&tokens, selected);
            for (state, flags) in [
                ("resting", PartStateFlags::NONE),
                ("hover", PartStateFlags::HOVER),
                ("pressed", PartStateFlags::PRESSED),
                ("focused", PartStateFlags::FOCUSED),
                ("focus-visible", PartStateFlags::FOCUS_VISIBLE),
                (
                    "focused+focus-visible",
                    PartStateFlags::FOCUSED | PartStateFlags::FOCUS_VISIBLE,
                ),
            ] {
                let resolved = cell_style.resolve(&PartState::new().with_flag(flags, true));
                let bg = match resolved.background {
                    Some(Background::Solid(c)) if c.a > 0 => c,
                    _ => container_bg,
                };
                let fg = color_from_rgb(resolved.text_color.expect("cell text color"));
                assert!(
                    meets_wcag(fg, bg, WcagLevel::AaNormal),
                    "{theme} cell selected={selected} {state} fg vs bg ({:.2}:1)",
                    contrast_ratio(fg, bg)
                );
                assert_eq!(resolved.border_width, None);
                if flags.contains(PartStateFlags::FOCUS_VISIBLE) {
                    let ring = resolved.focus_ring_color.expect("cell focus ring");
                    assert_eq!(resolved.focus_ring_width, Some(2.0));
                    assert_eq!(resolved.focus_ring_offset, Some(-2.0));
                    assert!(
                        meets_wcag(ring, bg, WcagLevel::UiComponent),
                        "{theme} cell focus ring vs bg ({:.2}:1)",
                        contrast_ratio(ring, bg)
                    );
                    assert!(
                        meets_wcag(ring, container_bg, WcagLevel::UiComponent),
                        "{theme} cell focus ring vs container ({:.2}:1)",
                        contrast_ratio(ring, container_bg)
                    );
                } else {
                    assert_eq!(resolved.focus_ring_width, None);
                }
            }
        }
    }

    let custom_sheet = StyleSheet::from_toml(
        r##"
        [parts.data_grid.base]
        bg = "#141418"
        border_width = 3
        border_color = "#737373"
        radius = 6

        [parts.data_grid_header.base]
        bg = "#202026"
        text_color = "#fafafa"

        [parts.data_grid_cell.base]
        text_color = "#e4e4e7"
        "##,
    )
    .unwrap();
    let custom_tokens = GeistTokens::from_sheet(&custom_sheet);
    let custom_container = data_grid_container_style(&custom_tokens).resolve(&PartState::new());
    assert_eq!(
        custom_container.background,
        Some(Background::Solid(Color::from_rgb8(0x14, 0x14, 0x18)))
    );
    assert_eq!(custom_container.radius, Some(6.0));
    let custom_bounds = Rect {
        x: 20.0,
        y: 14.0,
        width: 180.0,
        height: 96.0,
    };
    let metrics = data_grid_metrics(custom_bounds, None, &custom_tokens);
    assert_eq!(metrics.header_rect.x, custom_bounds.x + 3.0);
    assert_eq!(metrics.header_rect.y, custom_bounds.y + 3.0);
    assert_eq!(metrics.body_rect.width, custom_bounds.width - 6.0);
    let custom_header = data_grid_header_style(&custom_tokens).resolve(&PartState::new());
    assert_eq!(
        custom_header.background,
        Some(Background::Solid(Color::from_rgb8(0x20, 0x20, 0x26)))
    );
    let custom_cell = data_grid_cell_style(&custom_tokens, false).resolve(&PartState::new());
    assert_eq!(custom_cell.text_color, Some((0xe4, 0xe4, 0xe7)));
}

#[test]
fn data_grid_mounts_sorts_resizes_navigates_selects_and_passes_aria_audit() {
    let vp = Size {
        width: 640.0,
        height: 360.0,
    };
    let mut harness = TestHarness::new(DataGridHarnessApp::new(1.0), vp);

    // 1. Initial ARIA tree audit & O(1) virtualization.
    let sem = harness.semantics().unwrap();
    let violations = audit_semantics_tree(&sem);
    assert!(violations.is_empty(), "ARIA violations: {violations:?}");
    let grid_node = sem.find(ID_GRID).unwrap();
    assert_eq!(grid_node.role, Role::Grid);
    assert!(grid_node.multiselectable);
    assert_eq!(grid_node.set_size, Some(ROW_COUNT));
    assert!(
        grid_node.children.len() < 12,
        "expected O(1) virtualized rows, got {}",
        grid_node.children.len()
    );

    let header_row = sem.find(ID_HEADER_ROW).unwrap();
    assert_eq!(header_row.role, Role::GridRow);
    assert_eq!(header_row.children, COL_IDS);

    let row0 = sem.find(row_id(0)).unwrap();
    assert_eq!(row0.role, Role::GridRow);
    assert_eq!(row0.pos_in_set, Some(1));
    assert_eq!(row0.set_size, Some(ROW_COUNT));
    assert_eq!(row0.selected, Some(false));
    assert_eq!(row0.children, [cell_id(0, 0), cell_id(0, 1), cell_id(0, 2)]);

    let cell00 = sem.find(cell_id(0, 0)).unwrap();
    assert_eq!(cell00.role, Role::GridCell);
    assert_eq!(cell00.pos_in_set, Some(1));
    assert_eq!(cell00.set_size, Some(3));

    let sb = sem.find(ID_SCROLLBAR).unwrap();
    assert_eq!(sb.role, Role::ScrollBar);
    assert_eq!(sb.controls, [ID_GRID]);

    // 2. Column sort cycling via pointer click & keyboard Enter/Space, with vector SVG indicator.
    let col2_bounds = sem.find(COL_IDS[2]).unwrap().bounds;
    let col2_center = Point {
        x: col2_bounds.x + col2_bounds.width * 0.4,
        y: col2_bounds.y + col2_bounds.height * 0.5,
    };
    harness.click_at(col2_center);
    assert_eq!(
        harness.app().grid.sort_state(),
        Some(SortState {
            column_index: 2,
            direction: SortDirection::Ascending,
        })
    );
    let after_asc = harness.semantics().unwrap();
    assert_eq!(
        after_asc.find(COL_IDS[2]).unwrap().sort_direction,
        Some(ColumnSortDirection::Ascending)
    );
    let scene_asc = harness.paint_window_scene(WindowId::PRIMARY).unwrap();
    assert!(
        scene_asc
            .commands()
            .iter()
            .any(|cmd| matches!(cmd, DrawCmd::DrawSvg { .. }))
    );
    assert!(
        !scene_asc
            .commands()
            .iter()
            .any(|cmd| matches!(cmd, DrawCmd::DrawText { text, .. } if text.contains('↑') || text.contains('↓'))),
        "must render vector sort indicators instead of raw unicode arrows"
    );

    harness.press_key(Key::Enter);
    assert_eq!(
        harness.app().grid.sort_state(),
        Some(SortState {
            column_index: 2,
            direction: SortDirection::Descending,
        })
    );
    harness.press_key(Key::Space);
    assert_eq!(harness.app().grid.sort_state(), None);

    // 3. Column resize handle hover cursor, pointer drag + clamping, and Escape cancel.
    let resize0_x = harness.app().metrics.header_rect.x + harness.app().grid.columns()[0].width;
    let resize0_y = harness.app().metrics.header_rect.y + 16.0;
    harness.move_pointer(Point {
        x: resize0_x,
        y: resize0_y,
    });
    assert_eq!(
        harness.app().cursor_for(harness.cx().hovered(), false),
        CursorIcon::ColResize
    );
    harness.pointer_down(Point {
        x: resize0_x,
        y: resize0_y,
    });
    assert!(harness.is_pointer_captured());
    assert!(harness.app().grid.is_resizing());
    harness.move_pointer(Point {
        x: resize0_x + 400.0,
        y: resize0_y,
    });
    assert_eq!(harness.app().grid.columns()[0].width, 260.0);
    assert_eq!(harness.app().cursor_for(None, true), CursorIcon::ColResize);
    // Escape cancels active drag and restores 160.0.
    harness.press_key(Key::Escape);
    assert_eq!(harness.app().grid.columns()[0].width, 160.0);
    assert!(!harness.app().grid.is_resizing());
    assert!(!harness.is_pointer_captured());

    // Actual drag resize committed on pointer up.
    let resize0_x = harness.app().metrics.header_rect.x + harness.app().grid.columns()[0].width;
    harness.pointer_down(Point {
        x: resize0_x,
        y: resize0_y,
    });
    harness.move_pointer(Point {
        x: resize0_x - 30.0,
        y: resize0_y,
    });
    harness.pointer_up(Point {
        x: resize0_x - 30.0,
        y: resize0_y,
    });
    assert_eq!(harness.app().grid.columns()[0].width, 130.0);

    // 4. Tab into body cells, 2D keyboard navigation, Shift+ArrowDown multi-select, Ctrl+A select all.
    harness.press_key(Key::ArrowDown);
    assert_eq!(harness.app().grid.focused_header(), None);
    assert_eq!(
        harness.app().grid.focused_cell(),
        Some(DataGridCellCoord { row: 0, col: 2 })
    );
    let focused_scene = harness.paint_window_scene(WindowId::PRIMARY).unwrap();
    let focused_bounds = harness
        .semantics()
        .unwrap()
        .find(cell_id(0, 2))
        .unwrap()
        .bounds;
    let ring = harness.app().tokens.ring;
    assert!(focused_scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::StrokeRoundedRect { width, color, rect, .. }
            if *width == 2.0 && *color == ring && rect.width <= focused_bounds.width)
    }));

    harness.press_key(Key::Home);
    assert_eq!(
        harness.app().grid.focused_cell(),
        Some(DataGridCellCoord { row: 0, col: 0 })
    );
    harness.press_key(Key::End);
    assert_eq!(
        harness.app().grid.focused_cell(),
        Some(DataGridCellCoord { row: 0, col: 2 })
    );
    harness.press_key(Key::PageDown);
    assert!(harness.app().grid.focused_cell().unwrap().row >= 5);

    let anchor_row = harness.app().grid.focused_cell().unwrap().row;
    harness.press_key_with(
        Key::ArrowDown,
        Modifiers {
            shift: true,
            ..Default::default()
        },
    );
    assert!(harness.app().grid.is_row_selected(anchor_row));
    assert!(harness.app().grid.is_row_selected(anchor_row + 1));

    harness.press_key_with(
        Key::Character("a".into()),
        Modifiers {
            ctrl: true,
            ..Default::default()
        },
    );
    assert_eq!(harness.app().grid.selected_rows().len(), ROW_COUNT);

    harness.press_key_with(
        Key::End,
        Modifiers {
            ctrl: true,
            ..Default::default()
        },
    );
    assert_eq!(
        harness.app().grid.focused_cell(),
        Some(DataGridCellCoord {
            row: ROW_COUNT - 1,
            col: 2,
        })
    );
    assert!(harness.app().grid.scroll_offset().y > 0.0);
    assert!(audit_semantics_tree(&harness.semantics().unwrap()).is_empty());
}

#[test]
fn data_grid_renders_crisp_headers_and_dividers_at_fractional_scales_and_keeps_legacy_parts() {
    let tokens = GeistTokens::default();
    let mut engine = TextEngine::new();
    let vp = Size {
        width: 640.0,
        height: 360.0,
    };

    for scale in [1.0_f32, 1.25, 1.5, 2.0] {
        let mut harness = TestHarness::new(DataGridHarnessApp::new(f64::from(scale)), vp);
        let scene = harness.paint_window_scene(WindowId::PRIMARY).unwrap();
        assert!(audit_semantics_tree(&harness.semantics().unwrap()).is_empty());
        for label in ["Service", "Region", "Latency"] {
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
                .expect("column header label draw command");
            assert_eq!(
                engine.line_metrics(rect, text, style, align, scale).len(),
                1,
                "header wrapped at scale={scale} label={label}"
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
                "header clipped at scale={scale} label={label}"
            );
        }
    }

    // Backwards-compatible standalone builders still work cleanly and pass ARIA audit.
    let grid = DataGrid::new(
        ID_GRID,
        ID_HEADER_ROW,
        vec![DataGridColumn::new(COL_IDS[0], "Name", 140.0).with_resize_handle(RESIZE_IDS[0])],
        1,
        32.0,
        Size {
            width: 240.0,
            height: 96.0,
        },
        SelectionMode::Single,
    );
    let mut tree = UnstyledTree::default();
    tree.begin_frame(Default::default(), None);
    let row_rect = Rect {
        x: 0.0,
        y: 0.0,
        width: 140.0,
        height: 32.0,
    };
    tree.add_overlay(
        PartSpec::new(ID_GRID).semantics(
            SemanticsNode::new(ID_GRID, Role::Grid, "Legacy grid")
                .with_children([ID_HEADER_ROW, row_id(0)]),
        ),
        Rect {
            width: 140.0,
            height: 64.0,
            ..row_rect
        },
    );
    tree.add_overlay_child(
        ID_GRID,
        PartSpec::new(ID_HEADER_ROW).semantics(
            SemanticsNode::new(ID_HEADER_ROW, Role::GridRow, "Header").with_children([COL_IDS[0]]),
        ),
        row_rect,
    );
    if let Some((header, button)) = data_grid_sortable_column_header_parts(
        &grid,
        0,
        NodeId(500),
        tokens.control_layout(140.0),
        &tokens,
    ) {
        assert_eq!(header.id, NodeId(500));
        assert_eq!(button.id, COL_IDS[0]);
    }
    tree.add_overlay_child(
        ID_HEADER_ROW,
        data_grid_column_header_part(&grid, 0, tokens.control_layout(140.0), &tokens).unwrap(),
        row_rect,
    );
    tree.add_overlay_child(
        ID_HEADER_ROW,
        data_grid_resize_handle_part(RESIZE_IDS[0], 32.0, false, &tokens),
        Rect {
            x: 136.0,
            y: 0.0,
            width: 8.0,
            height: 32.0,
        },
    );
    tree.add_overlay_child(
        ID_GRID,
        PartSpec::new(row_id(0)).semantics(
            SemanticsNode::new(row_id(0), Role::GridRow, "Row 1").with_children([cell_id(0, 0)]),
        ),
        Rect {
            y: 32.0,
            ..row_rect
        },
    );
    tree.add_overlay_child(
        row_id(0),
        data_grid_cell_part(
            cell_id(0, 0),
            "api-gateway",
            140.0,
            32.0,
            false,
            DataGridCellOverflow::Wrap,
            &tokens,
        ),
        Rect {
            y: 32.0,
            ..row_rect
        },
    );
    tree.compute_layout(vp);
    assert!(audit_semantics_tree(&tree.semantics_tree()).is_empty());

    let mut div_scene = Scene::new();
    let mut div_cx = PaintCx::new(vp, &mut div_scene);
    paint_data_grid_dividers(&mut div_cx, row_rect, 1.5, [70.0], [16.0], &tokens);
    assert_eq!(div_scene.commands().len(), 2);
}
