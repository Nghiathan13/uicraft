//! Kiểm thử toàn diện **Wave 7 — Pha 7.1 (Reka UI Unstyled Headless Layer)**:
//! 1. **WCAG 2.2 Contrast Ratio** (`relative_luminance`, `contrast_ratio`, alpha compositing, `meets_wcag`).
//! 2. **`PartState` / `PartStateFlags` + `Style::when` + `BoxStyle::merge`** (zero-hardcoded-theme).
//! 3. **100.00% Pixel-Exact Partial Damage** trên cả **CPU (`SoftwareRenderer`)** lẫn **GPU (`GpuOffscreenRenderer`)**
//!    khi chuyển trạng thái `PartState` (LinearGradient + Shadow + FocusRing + RoundedClip + Text).
//! 4. **`UnstyledTree` E2E**: Taffy Layout + Auto-Semantics `bounds` + Hierarchy + `audit_semantics_tree() == 0`
//!    + `FocusVisible` modality (Pointer vs Keyboard vs TextInput) + **Z-order Overlay Hit-Test**
//!    + **Render Slot Escape Hatch** (`render_slot`) + **`uicraft-agent` (`snapshot` / `act`)**!

use std::cell::Cell;
use std::rc::Rc;

use taffy::prelude::{
    Dimension, FlexDirection, LengthPercentage, Size as TaffySize, Style as TaffyStyle,
};
use uicraft_agent::{ActStep, AgentAction, AgentTarget, act, snapshot};
use uicraft_behaviors::{
    Effect, InputEvent, Key, NodeId, PlatformProfile, Point, Rect, SemanticAction, SemanticsTree,
    Size, audit_semantics_tree,
};
use uicraft_primitives::{Button, Dialog, Switch, TextInput};
use uicraft_runtime::{
    App, BoxStyle, Color, DamageTracker, PaintCx, PartSpec, PartState, PartStateFlags, RuntimeCx,
    Scene, Style, TestHarness, TextAlign, TextEngine, UnstyledTree, WcagLevel, contrast_ratio,
    meets_wcag, relative_luminance,
};

#[test]
fn wcag_22_contrast_ratio_and_alpha_compositing() {
    let black = Color::from_rgb8(0, 0, 0);
    let white = Color::from_rgb8(255, 255, 255);

    assert!((relative_luminance(black) - 0.0).abs() < 1e-6);
    assert!((relative_luminance(white) - 1.0).abs() < 1e-6);

    let bw = contrast_ratio(black, white);
    assert!(
        (bw - 21.0).abs() < 1e-3,
        "Black/White phải đạt 21:1, thực tế={bw}"
    );
    assert!((contrast_ratio(white, white) - 1.0).abs() < 1e-6);

    // Chữ trắng trên nền xanh đậm (Tailwind slate-900 #0F172A) -> vượt chuẩn AAA (>= 7:1)
    let slate_900 = Color::from_rgb8(15, 23, 42);
    assert!(meets_wcag(white, slate_900, WcagLevel::AaaNormal));
    assert!(meets_wcag(white, slate_900, WcagLevel::AaNormal));

    // Màu xám trung tính trên nền tối: đủ cho UI component (>= 3:1) nhưng chưa đủ AAA
    let muted = Color::from_rgb8(120, 130, 150);
    assert!(meets_wcag(muted, slate_900, WcagLevel::UiComponent));
    assert!(!meets_wcag(muted, slate_900, WcagLevel::AaaNormal));

    // Trộn alpha: chữ trắng alpha 50% (128/255) trên nền đen phải có contrast thấp hơn hẳn chữ trắng đặc
    let semi_white = Color::from_rgba8(255, 255, 255, 128);
    let semi_ratio = contrast_ratio(semi_white, black);
    assert!(
        semi_ratio > 4.5 && semi_ratio < 8.0,
        "Semi-transparent white over black phải trộn alpha đúng, thực tế={semi_ratio}"
    );
}

#[test]
fn part_state_and_style_when_resolution_order() {
    let style = Style::new()
        .base(
            BoxStyle::new()
                .bg(Color::from_rgb8(30, 41, 59))
                .border(1.0, Color::from_rgb8(71, 85, 105))
                .radius(8.0)
                .text(14.0, false, (241, 245, 249)),
        )
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new().bg(Color::from_rgb8(51, 65, 85)),
        )
        .when(
            PartStateFlags::HOVER | PartStateFlags::OPEN,
            BoxStyle::new()
                .bg(Color::from_rgb8(37, 99, 235))
                .border(2.0, Color::from_rgb8(147, 197, 253)),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 3.0, Color::from_rgb8(56, 189, 248)),
        )
        .when(
            PartStateFlags::DISABLED,
            BoxStyle::new()
                .bg(Color::from_rgb8(15, 23, 42))
                .text_color((100, 116, 139)),
        );

    let idle = style.resolve(&PartState::new());
    assert_eq!(idle.radius, Some(8.0));
    assert_eq!(idle.focus_ring_width, None);

    let hover_open_fv = PartState::new()
        .with_flag(PartStateFlags::HOVER, true)
        .with_flag(PartStateFlags::OPEN, true)
        .with_flag(PartStateFlags::FOCUS_VISIBLE, true);
    let resolved = style.resolve(&hover_open_fv);
    assert_eq!(
        resolved.background,
        Some(uicraft_runtime::Background::Solid(Color::from_rgb8(
            37, 99, 235
        )))
    );
    assert_eq!(resolved.border_width, Some(2.0));
    assert_eq!(resolved.focus_ring_width, Some(2.0));
    // Giữ nguyên radius và font_size từ base
    assert_eq!(resolved.radius, Some(8.0));
    assert_eq!(resolved.font_size, Some(14.0));

    // Nhánh DISABLED khai báo cuối cùng sẽ thắng màu nền & màu chữ nhưng giữ nguyên radius
    let disabled = hover_open_fv.with_flag(PartStateFlags::DISABLED, true);
    let resolved_dis = style.resolve(&disabled);
    assert_eq!(
        resolved_dis.background,
        Some(uicraft_runtime::Background::Solid(Color::from_rgb8(
            15, 23, 42
        )))
    );
    assert_eq!(resolved_dis.text_color, Some((100, 116, 139)));
}

fn build_styled_state_scene(state_a: PartState, state_b: PartState) -> Scene {
    let mut scene = Scene::new();
    let mut cx = PaintCx::new(
        Size {
            width: 360.0,
            height: 200.0,
        },
        &mut scene,
    );
    cx.clear(10, 15, 28);

    let card_style = Style::new()
        .base(
            BoxStyle::new()
                .linear_gradient(
                    std::f32::consts::FRAC_PI_4,
                    Color::from_rgb8(30, 58, 138),
                    Color::from_rgb8(88, 28, 135),
                )
                .radius(12.0)
                .shadow(10.0, 0.0, 4.0, Color::from_rgba8(0, 0, 0, 120))
                .text(14.0, true, (248, 250, 252))
                .text_align(TextAlign::Center)
                .clip_rounded(true),
        )
        .when(
            PartStateFlags::HOVER,
            BoxStyle::new().linear_gradient(
                std::f32::consts::FRAC_PI_4,
                Color::from_rgb8(59, 130, 246),
                Color::from_rgb8(147, 51, 234),
            ),
        )
        .when(
            PartStateFlags::FOCUS_VISIBLE,
            BoxStyle::new().focus_ring(2.0, 3.0, Color::from_rgb8(56, 189, 248)),
        );

    card_style.resolve(&state_a).paint(
        &mut cx,
        Rect {
            x: 24.0,
            y: 36.0,
            width: 140.0,
            height: 64.0,
        },
        Some("Primary CTA".into()),
    );

    card_style.resolve(&state_b).paint(
        &mut cx,
        Rect {
            x: 196.0,
            y: 36.0,
            width: 140.0,
            height: 64.0,
        },
        Some("Secondary".into()),
    );

    scene
}

#[cfg(feature = "software")]
#[test]
fn box_style_state_transitions_pixel_exact_on_cpu() {
    let mut tracker = DamageTracker::new();
    let mut text_partial = TextEngine::new();
    let mut text_full = TextEngine::new();
    let mut sw_partial = uicraft_runtime::SoftwareRenderer::new(360, 200).expect("sw_partial");
    let mut sw_full = uicraft_runtime::SoftwareRenderer::new(360, 200).expect("sw_full");

    let s1 = build_styled_state_scene(PartState::new(), PartState::new());
    let d1 = tracker.diff_and_commit(&s1, 360, 200, 1.0);
    sw_partial.render_scene_damaged(&s1, &d1, &mut text_partial, 1.0);

    // Chuyển trạng thái nút trái sang HOVER + FOCUS_VISIBLE (chỉ nửa trái bị dirty!)
    let s2 = build_styled_state_scene(
        PartState::new()
            .with_flag(PartStateFlags::HOVER, true)
            .with_flag(PartStateFlags::FOCUS_VISIBLE, true),
        PartState::new(),
    );
    let d2 = tracker.diff_and_commit(&s2, 360, 200, 1.0);
    assert!(
        matches!(d2, uicraft_runtime::DamageReport::Partial(_)),
        "Chỉ nút trái đổi style -> phải ra Partial Damage, thực tế={d2:?}"
    );
    sw_partial.render_scene_damaged(&s2, &d2, &mut text_partial, 1.0);
    sw_full.render_scene(&s2, &mut text_full, 1.0);

    let p = sw_partial.pixmap().data();
    let f = sw_full.pixmap().data();
    let dirty = d2.partial_rects().expect("Phải có Partial Damage rects");
    let mut outside_diffs = 0usize;
    let mut max_channel_diff = 0u8;
    for y in 0..200u32 {
        for x in 0..360u32 {
            let i = ((y * 360 + x) * 4) as usize;
            if p[i..i + 4] != f[i..i + 4] {
                let in_dirty = dirty
                    .iter()
                    .any(|r| x >= r.x && x < r.right() && y >= r.y && y < r.bottom());
                if !in_dirty {
                    outside_diffs += 1;
                }
                for c in 0..4 {
                    let delta = p[i + c].abs_diff(f[i + c]);
                    if delta > max_channel_diff {
                        max_channel_diff = delta;
                    }
                }
            }
        }
    }
    assert_eq!(
        outside_diffs, 0,
        "Mọi pixel ngoài vùng DamageRect ({d2:?}) phải khớp 100.00% bit-for-bit!"
    );
    assert!(
        max_channel_diff <= 1,
        "CPU Partial Damage với BoxStyle + FocusRing + RoundedClip sai lệch tối đa <= 1 LSB (tiny-skia Bézier translation ULP), thực tế={max_channel_diff}"
    );
}

#[cfg(feature = "gpu")]
#[test]
fn box_style_state_transitions_pixel_exact_on_gpu() {
    let Ok(mut gpu_partial) = uicraft_runtime::GpuOffscreenRenderer::try_new(360, 200) else {
        eprintln!("[skip] Không có adapter GPU khả dụng trong môi trường test.");
        return;
    };
    let mut gpu_full = uicraft_runtime::GpuOffscreenRenderer::try_new(360, 200).expect("gpu_full");
    let mut tracker = DamageTracker::new();
    let mut text_partial = TextEngine::new();
    let mut text_full = TextEngine::new();

    let s1 = build_styled_state_scene(PartState::new(), PartState::new());
    let d1 = tracker.diff_and_commit(&s1, 360, 200, 1.0);
    gpu_partial.render_scene_damaged(&s1, &d1, &mut text_partial, 1.0);

    let s2 = build_styled_state_scene(
        PartState::new()
            .with_flag(PartStateFlags::HOVER, true)
            .with_flag(PartStateFlags::FOCUS_VISIBLE, true),
        PartState::new(),
    );
    let d2 = tracker.diff_and_commit(&s2, 360, 200, 1.0);
    assert!(matches!(d2, uicraft_runtime::DamageReport::Partial(_)));

    gpu_partial.render_scene_damaged(&s2, &d2, &mut text_partial, 1.0);
    gpu_full.render_scene(&s2, &mut text_full, 1.0);
    let partial_px = gpu_partial.readback_rgba();
    let full_px = gpu_full.readback_rgba();

    assert_eq!(
        partial_px, full_px,
        "GPU Partial Damage với BoxStyle + FocusRing + RoundedClip phải khớp 100.00% bit-for-bit!"
    );
}

// ============================================================================
// E2E App: UnstyledTree + uicraft-primitives + Render Slot Escape Hatch + uicraft-agent
// ============================================================================

const ID_ROOT: NodeId = NodeId(0);
const ID_BTN_OPEN: NodeId = NodeId(10);
const ID_SWITCH: NodeId = NodeId(11);
const ID_INPUT: NodeId = NodeId(12);
const ID_DIALOG: NodeId = NodeId(20);
const ID_DIALOG_CONFIRM: NodeId = NodeId(21);
const ID_DIALOG_CANCEL: NodeId = NodeId(22);
const ID_DIALOG_BACKDROP: NodeId = NodeId(23);

struct RekaDemoApp {
    tree: UnstyledTree,
    open_btn: Button,
    switch: Switch,
    input: TextInput,
    dialog: Dialog,
    cancel_btn: Button,
    confirm_btn: Button,
    focused: Option<NodeId>,
    hovered: Option<NodeId>,
    open_clicks: usize,
    confirm_clicks: usize,
    last_slot_focus_visible: Rc<Cell<bool>>,
    last_slot_open: Rc<Cell<bool>>,
    slot_calls: Rc<Cell<usize>>,
}

impl RekaDemoApp {
    fn new() -> Self {
        Self {
            tree: UnstyledTree::new(ID_ROOT, "Reka Unstyled Demo"),
            open_btn: Button::new(ID_BTN_OPEN),
            switch: Switch::new(ID_SWITCH, false),
            input: TextInput::single_line(ID_INPUT, "hello", PlatformProfile::WindowsLinux),
            dialog: Dialog::new(
                ID_DIALOG,
                ID_DIALOG_BACKDROP,
                ID_DIALOG_CANCEL,
                ID_DIALOG_CONFIRM,
            ),
            cancel_btn: Button::new(ID_DIALOG_CANCEL),
            confirm_btn: Button::new(ID_DIALOG_CONFIRM),
            focused: None,
            hovered: None,
            open_clicks: 0,
            confirm_clicks: 0,
            last_slot_focus_visible: Rc::new(Cell::new(false)),
            last_slot_open: Rc::new(Cell::new(false)),
            slot_calls: Rc::new(Cell::new(0)),
        }
    }

    fn apply_focus_effects(&mut self, effects: &[Effect]) {
        for eff in effects {
            match *eff {
                Effect::SetFocus(id) => {
                    self.focused = Some(id);
                    let _ = self.open_btn.set_focused(id == ID_BTN_OPEN);
                    let _ = self.switch.set_focused(id == ID_SWITCH);
                    let _ = self.input.set_focused(id == ID_INPUT);
                    let _ = self.confirm_btn.set_focused(id == ID_DIALOG_CONFIRM);
                }
                Effect::ClearFocus => {
                    self.focused = None;
                }
                Effect::Activated(ID_BTN_OPEN) => {
                    self.open_clicks += 1;
                    let effs = self.dialog.open(Some(ID_BTN_OPEN));
                    self.apply_focus_effects(&effs);
                }
                Effect::Activated(ID_DIALOG_CONFIRM) => {
                    self.confirm_clicks += 1;
                    let effs = self.dialog.close();
                    self.apply_focus_effects(&effs);
                }
                _ => {}
            }
        }
    }

    fn rebuild_tree(&mut self, viewport: Size) {
        let root_style = TaffyStyle {
            flex_direction: FlexDirection::Column,
            gap: TaffySize {
                width: LengthPercentage::length(12.0),
                height: LengthPercentage::length(12.0),
            },
            padding: taffy::Rect::length(16.0),
            size: TaffySize {
                width: Dimension::length(viewport.width as f32),
                height: Dimension::length(viewport.height as f32),
            },
            ..Default::default()
        };

        self.tree.begin_frame(root_style, self.focused);

        let btn_style = Style::new()
            .base(
                BoxStyle::new()
                    .bg(Color::from_rgb8(30, 41, 59))
                    .radius(8.0)
                    .text(14.0, true, (255, 255, 255)),
            )
            .when(
                PartStateFlags::HOVER,
                BoxStyle::new().bg(Color::from_rgb8(51, 65, 85)),
            )
            .when(
                PartStateFlags::FOCUS_VISIBLE,
                BoxStyle::new().focus_ring(2.0, 2.0, Color::from_rgb8(56, 189, 248)),
            );

        // 1. Open Dialog Button (dùng Render Slot Escape Hatch để ghi nhận resolved PartState!)
        let slot_fv = self.last_slot_focus_visible.clone();
        let slot_open = self.last_slot_open.clone();
        let slot_calls = self.slot_calls.clone();
        let open_btn_style = btn_style.clone();
        self.tree.add_part(
            None,
            PartSpec::new(ID_BTN_OPEN)
                .layout(TaffyStyle {
                    size: TaffySize {
                        width: Dimension::length(180.0),
                        height: Dimension::length(40.0),
                    },
                    ..Default::default()
                })
                .interactive(true)
                .state(
                    PartState::new()
                        .with_flag(PartStateFlags::PRESSED, self.open_btn.is_pressed())
                        .with_flag(PartStateFlags::OPEN, self.dialog.is_open()),
                )
                .semantics(
                    self.open_btn
                        .semantics_node("Open Confirm Dialog", Rect::default()),
                )
                .render_slot(move |cx, rect, state| {
                    slot_fv.set(state.is_focus_visible());
                    slot_open.set(state.is_open());
                    slot_calls.set(slot_calls.get() + 1);
                    open_btn_style.resolve(state).paint(
                        cx,
                        rect,
                        Some("Open Confirm Dialog".into()),
                    );
                }),
        );

        // 2. Switch (unstyled + Style::when)
        self.tree.add_part(
            None,
            PartSpec::new(ID_SWITCH)
                .layout(TaffyStyle {
                    size: TaffySize {
                        width: Dimension::length(160.0),
                        height: Dimension::length(36.0),
                    },
                    ..Default::default()
                })
                .interactive(true)
                .state(PartState::new().with_flag(PartStateFlags::CHECKED, self.switch.is_on()))
                .text("Notifications")
                .semantics(self.switch.semantics_node("Notifications", Rect::default()))
                .style(btn_style.clone().when(
                    PartStateFlags::CHECKED,
                    BoxStyle::new().bg(Color::from_rgb8(16, 185, 129)),
                )),
        );

        // 3. TextInput (text_input(true) -> FocusVisible luôn bật khi focus, kể cả click chuột!)
        self.tree.add_part(
            None,
            PartSpec::new(ID_INPUT)
                .layout(TaffyStyle {
                    size: TaffySize {
                        width: Dimension::length(240.0),
                        height: Dimension::length(38.0),
                    },
                    ..Default::default()
                })
                .interactive(true)
                .text_input(true)
                .text(self.input.text().to_string())
                .semantics(self.input.semantics_node("Project Name", Rect::default()))
                .style(btn_style.clone()),
        );

        // 4. Overlay Dialog (z_index = 20) nằm ĐÈ trực tiếp lên tọa độ của Open Button để test Z-order!
        if self.dialog.is_open() {
            let overlay_rect = Rect {
                x: 8.0,
                y: 8.0,
                width: 260.0,
                height: 150.0,
            };
            self.tree.add_overlay(
                PartSpec::new(ID_DIALOG)
                    .z_index(20)
                    .interactive(true)
                    .state(PartState::new().with_flag(PartStateFlags::OPEN, true))
                    .semantics(
                        self.dialog
                            .semantics_node(
                                "Confirm Action",
                                overlay_rect,
                                [ID_DIALOG_CANCEL, ID_DIALOG_CONFIRM],
                            )
                            .expect("dialog semantics khi đang mở"),
                    )
                    .style(
                        Style::new().base(
                            BoxStyle::new()
                                .bg(Color::from_rgb8(15, 23, 42))
                                .border(1.0, Color::from_rgb8(148, 163, 184))
                                .radius(12.0),
                        ),
                    ),
                overlay_rect,
            );

            // Nút Cancel bên trong Dialog (nhận focus đầu tiên từ FocusTrap!)
            let cancel_rect = Rect {
                x: 20.0,
                y: 96.0,
                width: 100.0,
                height: 36.0,
            };
            self.tree.add_overlay_child(
                ID_DIALOG,
                PartSpec::new(ID_DIALOG_CANCEL)
                    .interactive(true)
                    .text("Cancel")
                    .semantics(self.cancel_btn.semantics_node("Cancel", Rect::default()))
                    .style(btn_style.clone()),
                cancel_rect,
            );

            // Nút Confirm nằm ngay trên vùng nút Open ở lớp nền (x: 20..200, y: 16..56)!
            let confirm_rect = Rect {
                x: 20.0,
                y: 16.0,
                width: 180.0,
                height: 40.0,
            };
            self.tree.add_overlay_child(
                ID_DIALOG,
                PartSpec::new(ID_DIALOG_CONFIRM)
                    .interactive(true)
                    .text("Confirm")
                    .semantics(self.confirm_btn.semantics_node("Confirm", Rect::default()))
                    .style(btn_style),
                confirm_rect,
            );
        }

        self.tree.compute_layout(viewport);
    }
}

impl App for RekaDemoApp {
    fn layout(&mut self, viewport: Size) {
        self.rebuild_tree(viewport);
    }

    fn hit_test(&self, point: Point) -> Option<NodeId> {
        self.tree.hit_test(point)
    }

    fn on_event(&mut self, event: InputEvent, cx: &mut RuntimeCx) {
        self.hovered = cx.hovered();
        let fv_eff = self.tree.on_input_event(&event);
        cx.apply_effects(&fv_eff);

        if let InputEvent::KeyDown { key: Key::Tab, .. } = &event {
            let next = match self.focused {
                None | Some(ID_INPUT) => ID_BTN_OPEN,
                Some(ID_BTN_OPEN) => ID_SWITCH,
                Some(ID_SWITCH) => ID_INPUT,
                Some(other) => other,
            };
            self.apply_focus_effects(&[Effect::SetFocus(next)]);
            cx.request_redraw();
            return;
        }

        let mut all = Vec::new();
        if self.dialog.is_open() {
            all.extend(self.dialog.handle_event(&event));
        } else {
            all.extend(self.open_btn.handle_event(&event));
            all.extend(self.switch.handle_event(&event));
            all.extend(self.input.handle_event(&event, cx.now()));
        }

        self.apply_focus_effects(&all);
        cx.apply_effects(&all);
        if !all.is_empty() {
            self.rebuild_tree(cx.viewport());
            cx.request_redraw();
        }
    }

    fn paint(&mut self, cx: &mut PaintCx) {
        cx.clear(10, 15, 28);
        self.tree.paint(cx, self.hovered);
    }

    fn semantics(&self) -> Option<SemanticsTree> {
        Some(self.tree.semantics_tree())
    }
}

struct HarnessAgent(TestHarness<RekaDemoApp>);

impl AgentTarget for HarnessAgent {
    fn semantics(&self) -> Option<SemanticsTree> {
        self.0.semantics()
    }

    fn perform_semantic_action(&mut self, target: NodeId, action: SemanticAction) {
        self.0.semantic_action(target, action);
    }
}

#[test]
fn unstyled_tree_e2e_wiring_z_order_focus_visible_render_slot_and_agent() {
    let viewport = Size {
        width: 480.0,
        height: 320.0,
    };
    let mut agent = HarnessAgent(TestHarness::new(RekaDemoApp::new(), viewport));

    // 1. Auto-Semantics + Taffy bounds tự bơm -> 0 vi phạm WAI-ARIA 1.2!
    let tree = agent.0.semantics().expect("SemanticsTree phải có sẵn");
    let violations = audit_semantics_tree(&tree);
    assert!(
        violations.is_empty(),
        "UnstyledTree phải đạt 0 vi phạm WAI-ARIA 1.2, thực tế: {violations:?}"
    );
    let open_bounds = agent
        .0
        .app()
        .tree
        .bounds_of(ID_BTN_OPEN)
        .expect("Open button bounds");
    assert_eq!(open_bounds.width, 180.0);
    assert_eq!(open_bounds.height, 40.0);
    assert_eq!(tree.find(ID_BTN_OPEN).unwrap().bounds, open_bounds);

    // 2. FocusVisible: Click chuột vào Switch -> KHÔNG hiện focus-visible trên Button/Switch thường,
    //    sau đó bấm Tab -> hiện focus-visible trên Open Button và Render Slot nhận đúng cờ!
    agent.0.click_node(ID_SWITCH);
    assert!(agent.0.app().switch.is_on());
    assert!(!agent.0.app().tree.focus_visible().is_focus_visible());
    // Nhưng ô nhập văn bản (text_input=true) vẫn luôn true theo chuẩn W3C :focus-visible
    assert!(
        agent
            .0
            .app()
            .tree
            .focus_visible()
            .is_focus_visible_for(true)
    );

    // Nhấn Tab -> focus chuyển sang Input, Tab lần nữa -> Open Button với Keyboard modality!
    agent.0.press_key(Key::Tab);
    agent.0.press_key(Key::Tab);
    assert_eq!(agent.0.app().focused, Some(ID_BTN_OPEN));
    assert!(agent.0.app().tree.focus_visible().is_focus_visible());

    // Vẽ 1 frame -> Render Slot Escape Hatch phải được gọi và nhận `state.is_focus_visible() == true`!
    let mut scene = Scene::new();
    {
        let mut pcx = PaintCx::new(viewport, &mut scene);
        agent.0.app_mut().paint(&mut pcx);
    }
    assert!(agent.0.app().slot_calls.get() >= 1);
    assert!(agent.0.app().last_slot_focus_visible.get());
    assert!(!agent.0.app().last_slot_open.get());

    // 3. Z-order Overlay Hit-Test: Click mở Dialog -> tọa độ ngay giữa Open Button giờ phải trúng ID_DIALOG_CONFIRM!
    let open_center = Point {
        x: open_bounds.x + open_bounds.width * 0.5,
        y: open_bounds.y + open_bounds.height * 0.5,
    };
    agent.0.click_at(open_center);
    assert!(agent.0.app().dialog.is_open());
    assert_eq!(agent.0.app().open_clicks, 1);

    assert_eq!(
        agent.0.app().hit_test(open_center),
        Some(ID_DIALOG_CONFIRM),
        "Overlay z_index=20 phải chặn hit_test trên lớp nền!"
    );

    // Click lần nữa tại chính tọa độ đó -> bấm nút Confirm trên Dialog (KHÔNG lọt xuống Open Button)!
    agent.0.click_at(open_center);
    assert!(!agent.0.app().dialog.is_open());
    assert_eq!(agent.0.app().confirm_clicks, 1);
    assert_eq!(agent.0.app().open_clicks, 1);

    // 4. Kiểm tra toàn bộ hoạt động trơn tru với `uicraft-agent` (`snapshot` + `act`)!
    let snap = snapshot(&agent).expect("uicraft-agent snapshot");
    assert_eq!(snap.window.as_deref(), Some("Reka Unstyled Demo"));
    let input_ref = snap
        .components
        .iter()
        .find(|c| c.label == "Project Name")
        .expect("Phải thấy TextInput trong snapshot")
        .ref_id
        .clone();
    let open_ref = snap
        .components
        .iter()
        .find(|c| c.label == "Open Confirm Dialog")
        .expect("Phải thấy Open button trong snapshot")
        .ref_id
        .clone();

    let res1 = act(
        &mut agent,
        ActStep {
            ref_id: input_ref,
            action: AgentAction::SetText {
                text: "reka-native-ui".to_string(),
            },
            confirmed: false,
        },
    );
    assert!(
        res1.is_ok(),
        "uicraft-agent SetText phải thành công: {res1:?}"
    );

    let res2 = act(
        &mut agent,
        ActStep {
            ref_id: open_ref,
            action: AgentAction::Click,
            confirmed: false,
        },
    );
    assert!(
        res2.is_ok(),
        "uicraft-agent Click phải thành công: {res2:?}"
    );
    assert_eq!(agent.0.app().input.text(), "reka-native-ui");
    assert!(agent.0.app().dialog.is_open());

    // Audit lại SemanticsTree khi Dialog đang mở -> vẫn phải 0 vi phạm!
    let open_tree = agent.0.semantics().expect("SemanticsTree khi mở Dialog");
    assert!(
        audit_semantics_tree(&open_tree).is_empty(),
        "SemanticsTree khi mở Dialog Overlay phải đạt 0 vi phạm WAI-ARIA!"
    );
}

#[test]
fn unstyled_tree_retained_in_place_mutation_and_layout_cache_invalidation() {
    let mut tree = UnstyledTree::new(NodeId(0), "Retained Test");
    let vp = Size {
        width: 800.0,
        height: 400.0,
    };
    let root_style = TaffyStyle {
        flex_direction: FlexDirection::Row,
        size: TaffySize {
            width: Dimension::percent(1.0),
            height: Dimension::percent(1.0),
        },
        ..Default::default()
    };
    let cell_layout = TaffyStyle {
        size: TaffySize {
            width: Dimension::length(120.0),
            height: Dimension::length(40.0),
        },
        ..Default::default()
    };
    let base_style = Style::new().base(BoxStyle::new().bg(Color::from_rgb8(30, 41, 59)));
    let hot_style = Style::new().base(BoxStyle::new().bg(Color::from_rgb8(37, 99, 235)));

    // Frame 1: cold Taffy layout
    tree.begin_frame(root_style.clone(), None);
    tree.add_part(
        None,
        PartSpec::new(NodeId(1))
            .layout(cell_layout.clone())
            .interactive(true)
            .text("A")
            .style(base_style.clone()),
    );
    tree.add_part(
        None,
        PartSpec::new(NodeId(2))
            .layout(cell_layout.clone())
            .interactive(true)
            .text("B")
            .style(base_style.clone()),
    );
    tree.compute_layout(vp);
    assert_eq!(tree.layout_cache_hits(), 0);
    let r1 = tree.bounds_of(NodeId(1)).unwrap();
    let r2 = tree.bounds_of(NodeId(2)).unwrap();
    assert!((r1.width - 120.0).abs() < 0.01 && (r2.x - 120.0).abs() < 0.01);

    // Frame 2: Retained in-place visual update (0 begin_frame, 0 Taffy!)
    assert!(tree.update_part_style(NodeId(2), hot_style.clone()));
    assert!(tree.update_part_text(NodeId(2), Some("B-hot".into())));
    assert!(tree.update_part_state(
        NodeId(2),
        PartState::new().with_flag(PartStateFlags::SELECTED, true)
    ));
    tree.set_focused(Some(NodeId(2)));
    tree.compute_layout(vp);
    assert_eq!(
        tree.layout_cache_hits(),
        1,
        "Retained visual mutation phải bỏ qua hoàn toàn Taffy"
    );
    assert_eq!(tree.bounds_of(NodeId(2)), Some(r2));

    // Frame 3: Immediate begin_frame với cùng cấu trúc & layout style -> Automatic Layout Cache Hit!
    tree.begin_frame(root_style.clone(), Some(NodeId(2)));
    tree.add_part(
        None,
        PartSpec::new(NodeId(1))
            .layout(cell_layout.clone())
            .interactive(true)
            .text("A")
            .style(base_style.clone()),
    );
    tree.add_part(
        None,
        PartSpec::new(NodeId(2))
            .layout(cell_layout.clone())
            .interactive(true)
            .text("B-immediate")
            .style(hot_style.clone()),
    );
    tree.compute_layout(vp);
    assert_eq!(
        tree.layout_cache_hits(),
        2,
        "begin_frame với cùng TaffyStyle phải hit Automatic Layout Cache"
    );
    assert_eq!(tree.bounds_of(NodeId(2)), Some(r2));

    // Frame 4: Đổi layout 1 phần tử qua `update_part_layout` -> phải invalidate & chạy lại Taffy!
    let wider = TaffyStyle {
        size: TaffySize {
            width: Dimension::length(200.0),
            height: Dimension::length(40.0),
        },
        ..Default::default()
    };
    assert!(tree.update_part_layout(NodeId(1), wider));
    tree.compute_layout(vp);
    assert_eq!(
        tree.layout_cache_hits(),
        2,
        "Đổi layout phải làm mất hiệu lực Layout Cache và chạy lại Taffy"
    );
    let r2_moved = tree.bounds_of(NodeId(2)).unwrap();
    assert!(
        (r2_moved.x - 200.0).abs() < 0.01,
        "NodeId(2) phải dịch sang x=200 sau khi NodeId(1) mở rộng, thực tế={r2_moved:?}"
    );
}

#[test]
fn style_and_render_slot_compose_without_clobbering_background() {
    let vp = Size {
        width: 240.0,
        height: 80.0,
    };
    let mut tree = UnstyledTree::new(NodeId(0), "Compose Style + RenderSlot");
    tree.begin_frame(
        TaffyStyle {
            size: TaffySize {
                width: Dimension::length(240.0),
                height: Dimension::length(80.0),
            },
            ..Default::default()
        },
        None,
    );

    let bg_default = Color::from_rgb8(24, 24, 27);
    let bg_hover = Color::from_rgb8(39, 39, 42);
    let accent_dot = Color::from_rgb8(56, 189, 248);

    tree.add_part(
        None,
        PartSpec::new(NodeId(1))
            .layout(TaffyStyle {
                size: TaffySize {
                    width: Dimension::length(200.0),
                    height: Dimension::length(32.0),
                },
                ..Default::default()
            })
            .interactive(true)
            .style(
                Style::new()
                    .base(BoxStyle::new().bg(bg_default).radius(8.0))
                    .when(PartStateFlags::HOVER, BoxStyle::new().bg(bg_hover)),
            )
            .render_slot(move |cx, rect, _| {
                cx.fill_rounded_rect(
                    Rect {
                        x: rect.x + 12.0,
                        y: rect.y + 8.0,
                        width: 16.0,
                        height: 16.0,
                    },
                    4.0,
                    accent_dot,
                );
            }),
    );
    tree.compute_layout(vp);

    let mut scene = Scene::new();
    {
        let mut cx = PaintCx::new(vp, &mut scene);
        tree.paint(&mut cx, Some(NodeId(1)));
    }
    let has_hover_bg = scene.commands().iter().any(
        |cmd| matches!(cmd, uicraft_runtime::DrawCmd::FillRoundedRect { color, .. } if *color == bg_hover),
    );
    let has_slot_dot = scene.commands().iter().any(
        |cmd| matches!(cmd, uicraft_runtime::DrawCmd::FillRoundedRect { color, .. } if *color == accent_dot),
    );
    assert!(
        has_hover_bg,
        "Styled hover background must still be painted when render_slot is attached"
    );
    assert!(
        has_slot_dot,
        "Custom render_slot content must paint on top of the styled background"
    );
}
