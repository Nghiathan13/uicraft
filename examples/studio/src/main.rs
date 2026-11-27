//! **Native Rust UI Studio (`examples/studio`)** — 1 Demo hợp nhất duy nhất phủ trọn:
//! - **27 Behaviors (`uicraft-behaviors`)** xếp theo 9 nhóm ở cột trái.
//! - **51 Unstyled Headless Primitives (`uicraft-primitives`)** chọn trực tiếp ở thanh Primitive Tabs phía trên.
//! - **3 Live Hot-Reload Themes** (`1` Minimal Dark JSON · `2` Light Editorial TOML · `3` High-Contrast AAA).
//! - **Live Inspector cột phải**: `FocusVisible` modality, `audit_semantics_tree()` real-time (`0 lỗi ✅`),
//!   luồng `Effect` trực tiếp, và `uicraft-agent` (`F11` in JSON `snapshot()`, `F12` in `SemanticsTree`).

mod catalog;
mod demos;
mod state;

use std::collections::VecDeque;
use std::path::PathBuf;

use uicraft_behaviors::{
    Effect, InputEvent, Key, NodeId, Point, PointerButton, Rect, Role, SemanticsNode,
    SemanticsTree, Size, audit_semantics_tree,
};
use uicraft_runtime::taffy::prelude::{Dimension, Size as TaffySize, Style as TaffyStyle};
use uicraft_runtime::{
    App, Color, PaintCx, PartSpec, RuntimeCx, StyleHotReloader, TextStyle, UnstyledTree,
    WindowConfig,
};

use crate::catalog::{BehaviorGroup, PrimitiveDemo};
use crate::demos::{
    build_demo, chip_style, handle_demo_event, part_state, place_label, place_part,
};
use crate::state::{DemoStage, ID_ROOT, ID_STAGE_BG, TIMER_HOT_RELOAD, ThemePalette};

const ID_HEADER: NodeId = NodeId(15);
const ID_THEME_0: NodeId = NodeId(10);
const ID_THEME_1: NodeId = NodeId(11);
const ID_THEME_2: NodeId = NodeId(12);
const ID_SIDEBAR_BG: NodeId = NodeId(18);
const ID_INSPECTOR_BG: NodeId = NodeId(19);
const ID_BEHAVIOR_BASE: u64 = 20;
const ID_DEMO_TAB_BASE: u64 = 40;

fn style_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("styles")
        .join(name)
}

pub struct StudioApp {
    reloader: StyleHotReloader,
    active_theme: usize,
    active_group: BehaviorGroup,
    active_demo: PrimitiveDemo,
    tree: UnstyledTree,
    stage: DemoStage,
    focused: Option<NodeId>,
    hovered: Option<NodeId>,
    effect_log: VecDeque<String>,
    last_aria_violations: usize,
    last_agent_count: usize,
    timer_armed: bool,
}

impl StudioApp {
    pub fn new() -> Self {
        let reloader =
            StyleHotReloader::new(style_path("minimal_dark.json")).expect("load minimal_dark");
        let active_group = BehaviorGroup::FocusPress;
        let active_demo = active_group.demos()[0];
        Self {
            reloader,
            active_theme: 0,
            active_group,
            active_demo,
            tree: UnstyledTree::new(
                ID_ROOT,
                "Native Rust UI Studio (27 Behaviors · 51 Primitives)",
            ),
            stage: DemoStage::new(),
            focused: None,
            hovered: None,
            effect_log: VecDeque::with_capacity(10),
            last_aria_violations: 0,
            last_agent_count: 0,
            timer_armed: false,
        }
    }

    pub fn switch_theme(&mut self, index: usize) {
        let file = match index {
            0 => "minimal_dark.json",
            1 => "light_editorial.toml",
            _ => "high_contrast.json",
        };
        if self.reloader.switch_file(style_path(file)).is_ok() {
            self.active_theme = index;
            self.push_log(format!(
                "Theme -> {}",
                self.reloader.sheet().name().unwrap_or(file)
            ));
        }
    }

    pub fn select_group(&mut self, group: BehaviorGroup) {
        self.active_group = group;
        self.active_demo = group.demos()[0];
        self.focused = None;
        self.push_log(format!("Behavior -> {}", group.title()));
    }

    pub fn select_demo(&mut self, demo: PrimitiveDemo) {
        self.active_demo = demo;
        self.focused = None;
        self.push_log(format!("Primitive -> {}", demo.label()));
    }

    fn push_log(&mut self, entry: String) {
        if self.effect_log.len() >= 8 {
            self.effect_log.pop_front();
        }
        self.effect_log.push_back(entry);
    }

    fn record_effects(&mut self, effects: &[Effect]) {
        for eff in effects {
            match eff {
                Effect::SetFocus(id) => {
                    self.focused = Some(*id);
                    self.push_log(format!("SetFocus(n{})", id.0));
                }
                Effect::ClearFocus => {
                    self.focused = None;
                    self.push_log("ClearFocus".into());
                }
                Effect::Activated(id) => self.push_log(format!("Activated(n{})", id.0)),
                Effect::CheckedChanged { target, state } => {
                    self.push_log(format!("Checked(n{}, {:?})", target.0, state));
                }
                Effect::SelectionChanged(ids) => {
                    self.push_log(format!("Selection({} items)", ids.len()));
                }
                Effect::OpenChanged { target, open } => {
                    self.push_log(format!("Open(n{}, {})", target.0, open));
                }
                Effect::ValueChanged { target, value } => {
                    self.push_log(format!("Value(n{}, {:.1})", target.0, value));
                }
                Effect::TextChanged { target, .. } => {
                    self.push_log(format!("TextChanged(n{})", target.0));
                }
                Effect::CapturePointer(id) => self.push_log(format!("CapturePointer(n{})", id.0)),
                Effect::ScheduleTimer { id, delay_ms } => {
                    self.push_log(format!("Timer(t{}, {}ms)", id.0, delay_ms));
                }
                Effect::Reordered { item, from, to } => {
                    self.push_log(format!("Reordered(n{}, {}→{})", item.0, from, to));
                }
                _ => {}
            }
        }
    }

    fn rebuild(&mut self, viewport: Size) {
        let pal = ThemePalette::from_sheet(self.reloader.sheet());
        let w = viewport.width.max(960.0);
        let h = viewport.height.max(580.0);

        let root_taffy = TaffyStyle {
            size: TaffySize {
                width: Dimension::length(w as f32),
                height: Dimension::length(h as f32),
            },
            ..Default::default()
        };
        self.tree.begin_frame(root_taffy, self.focused);

        // ====================================================================
        // 1. TOP BAR (Header + ImageAtlas Avatar/Icon + 3 Hot-Reload Themes)
        // ====================================================================
        let header_h = 54.0;
        let avatar = self.stage.avatar.clone();
        let sparkle = self.stage.sparkle.clone();
        let theme_name = self.reloader.sheet().name().unwrap_or("Custom").to_string();
        let surface = pal.surface;
        let border = pal.border;
        let fg = pal.fg;
        let accent = pal.accent;
        place_part(
            &mut self.tree,
            PartSpec::new(ID_HEADER)
                .z_index(1)
                .render_slot(move |cx, r, _| {
                    cx.fill_rounded_rect(r, 0.0, surface);
                    cx.fill_rounded_rect(
                        Rect {
                            x: r.x,
                            y: r.y + r.height - 1.0,
                            width: r.width,
                            height: 1.0,
                        },
                        0.0,
                        border,
                    );
                    cx.draw_image(
                        Rect {
                            x: r.x + 14.0,
                            y: r.y + 9.0,
                            width: 36.0,
                            height: 36.0,
                        },
                        avatar.clone(),
                        18.0,
                        Color::from_rgb8(255, 255, 255),
                    );
                    cx.draw_icon(
                        Rect {
                            x: r.x + 58.0,
                            y: r.y + 18.0,
                            width: 18.0,
                            height: 18.0,
                        },
                        sparkle.clone(),
                        accent,
                    );
                    cx.draw_text_left(
                        Rect {
                            x: r.x + 82.0,
                            y: r.y + 8.0,
                            width: 420.0,
                            height: 38.0,
                        },
                        &format!(
                            "Native Rust UI Studio · 27 Behaviors / 51 Primitives ({theme_name})"
                        ),
                        TextStyle::new(14.0, (fg.r, fg.g, fg.b)).bold(true),
                    );
                }),
            Rect {
                x: 0.0,
                y: 0.0,
                width: w,
                height: header_h,
            },
        );

        for (i, (tid, lbl)) in [
            (ID_THEME_0, "1. Dark JSON"),
            (ID_THEME_1, "2. Editorial TOML"),
            (ID_THEME_2, "3. AAA"),
        ]
        .into_iter()
        .enumerate()
        {
            let bw = if i == 2 { 86.0 } else { 126.0 };
            let bx = w - 364.0
                + match i {
                    0 => 0.0,
                    1 => 134.0,
                    _ => 268.0,
                };
            place_part(
                &mut self.tree,
                PartSpec::new(tid)
                    .z_index(2)
                    .interactive(true)
                    .state(part_state(self.active_theme == i, false, false))
                    .text(lbl)
                    .semantics(SemanticsNode::new(tid, Role::Button, lbl))
                    .style(chip_style(&pal, self.active_theme == i)),
                Rect {
                    x: bx,
                    y: 11.0,
                    width: bw,
                    height: 32.0,
                },
            );
        }

        // ====================================================================
        // 2. LEFT SIDEBAR (9 Behavior Groups)
        // ====================================================================
        let sidebar_w = 216.0;
        let body_y = header_h + 10.0;
        let body_h = h - body_y - 12.0;
        place_part(
            &mut self.tree,
            PartSpec::new(ID_SIDEBAR_BG)
                .z_index(1)
                .style(pal.card_style.clone()),
            Rect {
                x: 12.0,
                y: body_y,
                width: sidebar_w,
                height: body_h,
            },
        );
        place_label(
            &mut self.tree,
            NodeId(16),
            Rect {
                x: 24.0,
                y: body_y + 10.0,
                width: 190.0,
                height: 22.0,
            },
            "BEHAVIORS (27 Modules)".into(),
            pal.fg_muted,
            11.0,
            true,
        );
        for (idx, &grp) in BehaviorGroup::ALL.iter().enumerate() {
            let gid = NodeId(ID_BEHAVIOR_BASE + idx as u64);
            let active = grp == self.active_group;
            place_part(
                &mut self.tree,
                PartSpec::new(gid)
                    .z_index(2)
                    .interactive(true)
                    .state(part_state(active, false, false))
                    .text(grp.title())
                    .semantics(SemanticsNode::new(gid, Role::Button, grp.title()))
                    .style(chip_style(&pal, active)),
                Rect {
                    x: 22.0,
                    y: body_y + 38.0 + idx as f64 * 42.0,
                    width: sidebar_w - 20.0,
                    height: 36.0,
                },
            );
        }

        // ====================================================================
        // 3. CENTER PANEL: Behavior Header + Primitive Switcher Tabs + Live Stage
        // ====================================================================
        let inspector_w = 248.0;
        let center_x = 12.0 + sidebar_w + 12.0;
        let center_w = (w - center_x - inspector_w - 24.0).max(460.0);

        // Thanh thông tin Behavior đang chọn
        place_label(
            &mut self.tree,
            NodeId(17),
            Rect {
                x: center_x,
                y: body_y,
                width: center_w,
                height: 22.0,
            },
            format!(
                "{}  ·  {}",
                self.active_group.title(),
                self.active_group.behaviors_summary()
            ),
            pal.accent,
            13.0,
            true,
        );

        // Primitive Switcher Tabs (tự xuống dòng gọn nếu nhiều tab!)
        let demos = self.active_group.demos();
        let mut tx = center_x;
        let mut ty = body_y + 28.0;
        let mut max_tab_y = ty + 32.0;
        for (i, &demo) in demos.iter().enumerate() {
            let tw = (demo.label().len() as f64 * 8.2 + 22.0).clamp(84.0, 168.0);
            if tx + tw > center_x + center_w && tx > center_x {
                tx = center_x;
                ty += 38.0;
            }
            let did = NodeId(ID_DEMO_TAB_BASE + i as u64);
            let active = demo == self.active_demo;
            place_part(
                &mut self.tree,
                PartSpec::new(did)
                    .z_index(2)
                    .interactive(true)
                    .state(part_state(active, false, false))
                    .text(demo.label())
                    .semantics(SemanticsNode::new(did, Role::Button, demo.label()))
                    .style(chip_style(&pal, active)),
                Rect {
                    x: tx,
                    y: ty,
                    width: tw,
                    height: 32.0,
                },
            );
            tx += tw + 8.0;
            max_tab_y = ty + 32.0;
        }

        // Khung Sân khấu tương tác chính (Live Interactive Stage)
        let hint_y = max_tab_y + 10.0;
        place_label(
            &mut self.tree,
            NodeId(60),
            Rect {
                x: center_x,
                y: hint_y,
                width: center_w,
                height: 22.0,
            },
            self.active_demo.hint().to_string(),
            pal.fg_muted,
            12.5,
            false,
        );

        let stage_y = hint_y + 28.0;
        let stage_rect = Rect {
            x: center_x,
            y: stage_y,
            width: center_w,
            height: (h - stage_y - 12.0).max(260.0),
        };
        place_part(
            &mut self.tree,
            PartSpec::new(ID_STAGE_BG)
                .z_index(1)
                .style(pal.card_style.clone()),
            stage_rect,
        );

        // Dựng Primitive Demo đang chọn trực tiếp lên sân khấu!
        build_demo(
            &mut self.stage,
            self.active_demo,
            &mut self.tree,
            &pal,
            stage_rect,
        );

        // ====================================================================
        // 4. RIGHT LIVE INSPECTOR (FocusVisible · ARIA Audit · Effects · Agent)
        // ====================================================================
        let insp_x = center_x + center_w + 12.0;
        let insp_r = Rect {
            x: insp_x,
            y: body_y,
            width: inspector_w,
            height: body_h,
        };
        let fv_mode = format!("{:?}", self.tree.focus_visible().modality());
        let focused_txt = match self.focused {
            Some(id) => format!("n{}", id.0),
            None => "None".into(),
        };
        let aria_ok = self.last_aria_violations == 0;
        let aria_txt = if aria_ok {
            "WAI-ARIA 1.2: 0 lỗi ✅".to_string()
        } else {
            format!("WAI-ARIA 1.2: {} lỗi!", self.last_aria_violations)
        };
        let agent_txt = format!("uicraft-agent components: {}", self.last_agent_count);
        let logs: Vec<String> = self.effect_log.iter().cloned().collect();
        let fg_i = pal.fg;
        let muted_i = pal.fg_muted;
        let suc_i = pal.success;
        let acc_i = pal.accent;
        let card_bg = pal.surface;
        let card_bd = pal.border;

        place_part(
            &mut self.tree,
            PartSpec::new(ID_INSPECTOR_BG)
                .z_index(1)
                .render_slot(move |cx, rect, _| {
                    cx.fill_rounded_rect(rect, 12.0, card_bg);
                    cx.stroke_rounded_rect(rect, 12.0, 1.0, card_bd);
                    let lx = rect.x + 12.0;
                    let lw = rect.width - 24.0;
                    cx.draw_text_left(
                        Rect {
                            x: lx,
                            y: rect.y + 10.0,
                            width: lw,
                            height: 20.0,
                        },
                        "LIVE INSPECTOR",
                        TextStyle::new(11.5, (muted_i.r, muted_i.g, muted_i.b)).bold(true),
                    );
                    cx.draw_text_left(
                        Rect {
                            x: lx,
                            y: rect.y + 34.0,
                            width: lw,
                            height: 22.0,
                        },
                        &aria_txt,
                        TextStyle::new(13.0, (suc_i.r, suc_i.g, suc_i.b)).bold(true),
                    );
                    cx.draw_text_left(
                        Rect {
                            x: lx,
                            y: rect.y + 58.0,
                            width: lw,
                            height: 20.0,
                        },
                        &format!("FocusVisible: {fv_mode}"),
                        TextStyle::new(12.5, (fg_i.r, fg_i.g, fg_i.b)),
                    );
                    cx.draw_text_left(
                        Rect {
                            x: lx,
                            y: rect.y + 80.0,
                            width: lw,
                            height: 20.0,
                        },
                        &format!("Focused: {focused_txt}"),
                        TextStyle::new(12.5, (fg_i.r, fg_i.g, fg_i.b)),
                    );
                    cx.draw_text_left(
                        Rect {
                            x: lx,
                            y: rect.y + 102.0,
                            width: lw,
                            height: 20.0,
                        },
                        &agent_txt,
                        TextStyle::new(12.5, (acc_i.r, acc_i.g, acc_i.b)),
                    );
                    cx.draw_text_left(
                        Rect {
                            x: lx,
                            y: rect.y + 126.0,
                            width: lw,
                            height: 20.0,
                        },
                        "F11: Agent JSON · F12: Tree",
                        TextStyle::new(11.0, (muted_i.r, muted_i.g, muted_i.b)),
                    );
                    cx.draw_text_left(
                        Rect {
                            x: lx,
                            y: rect.y + 156.0,
                            width: lw,
                            height: 20.0,
                        },
                        "EFFECT STREAM",
                        TextStyle::new(11.0, (muted_i.r, muted_i.g, muted_i.b)).bold(true),
                    );
                    for (i, line) in logs.iter().rev().enumerate() {
                        cx.draw_text_left(
                            Rect {
                                x: lx,
                                y: rect.y + 180.0 + i as f64 * 22.0,
                                width: lw,
                                height: 20.0,
                            },
                            line,
                            TextStyle::new(11.5, (fg_i.r, fg_i.g, fg_i.b)),
                        );
                    }
                }),
            insp_r,
        );

        self.tree.compute_layout(Size {
            width: w,
            height: h,
        });

        // Tự động kiểm định WAI-ARIA 1.2 & đếm uicraft-agent snapshot ngay tại mỗi frame layout!
        let sem = self.tree.semantics_tree();
        self.last_aria_violations = audit_semantics_tree(&sem).len();
        self.last_agent_count = uicraft_agent::snapshot_tree(&sem).components.len();
    }
}

impl Default for StudioApp {
    fn default() -> Self {
        Self::new()
    }
}

impl App for StudioApp {
    fn layout(&mut self, viewport: Size) {
        self.rebuild(viewport);
    }

    fn hit_test(&self, point: Point) -> Option<NodeId> {
        self.tree.hit_test(point)
    }

    fn on_event(&mut self, event: InputEvent, cx: &mut RuntimeCx) {
        self.hovered = cx.hovered();
        if !self.timer_armed {
            self.timer_armed = true;
            cx.apply_effects(&[Effect::ScheduleTimer {
                id: TIMER_HOT_RELOAD,
                delay_ms: 250,
            }]);
        }

        if let InputEvent::TimerFired(TIMER_HOT_RELOAD) = event {
            if matches!(self.reloader.poll_reload(), Ok(true)) {
                self.push_log("Hot-reloaded StyleSheet!".into());
                self.rebuild(cx.viewport());
                cx.request_redraw();
            }
            cx.apply_effects(&[Effect::ScheduleTimer {
                id: TIMER_HOT_RELOAD,
                delay_ms: 250,
            }]);
            return;
        }

        let fv_eff = self.tree.on_input_event(&event);
        cx.apply_effects(&fv_eff);

        // Phím F11 in JSON `uicraft-agent::snapshot()`, F12 in `SemanticsTree` ra terminal!
        if let InputEvent::KeyDown { key, .. } = &event {
            match key {
                Key::F11 => {
                    let snap = uicraft_agent::snapshot_tree(&self.tree.semantics_tree());
                    println!(
                        "\n=== uicraft-agent::snapshot() ===\n{}",
                        snap.to_json_pretty()
                    );
                    self.push_log("Printed Agent JSON (F11)".into());
                    return;
                }
                Key::F12 => {
                    let tree = self.tree.semantics_tree();
                    println!(
                        "\n=== SemanticsTree ({} nodes, {} ARIA violations) ===\n{:#?}",
                        tree.nodes.len(),
                        audit_semantics_tree(&tree).len(),
                        tree
                    );
                    self.push_log("Printed SemanticsTree (F12)".into());
                    return;
                }
                _ => {}
            }
        }

        // Bấm nút chuyển Theme / Behavior Group / Primitive Tab trên thanh Chrome
        if let InputEvent::PointerDown {
            button: PointerButton::Primary,
            target: Some(tid),
            ..
        }
        | InputEvent::SemanticAction {
            target: tid,
            action: uicraft_behaviors::SemanticAction::Click,
        } = &event
        {
            match *tid {
                ID_THEME_0 => {
                    self.switch_theme(0);
                    self.rebuild(cx.viewport());
                    cx.request_redraw();
                    return;
                }
                ID_THEME_1 => {
                    self.switch_theme(1);
                    self.rebuild(cx.viewport());
                    cx.request_redraw();
                    return;
                }
                ID_THEME_2 => {
                    self.switch_theme(2);
                    self.rebuild(cx.viewport());
                    cx.request_redraw();
                    return;
                }
                id if id.0 >= ID_BEHAVIOR_BASE
                    && id.0 < ID_BEHAVIOR_BASE + BehaviorGroup::ALL.len() as u64 =>
                {
                    let idx = (id.0 - ID_BEHAVIOR_BASE) as usize;
                    self.select_group(BehaviorGroup::ALL[idx]);
                    self.rebuild(cx.viewport());
                    cx.request_redraw();
                    return;
                }
                id if id.0 >= ID_DEMO_TAB_BASE
                    && id.0 < ID_DEMO_TAB_BASE + self.active_group.demos().len() as u64 =>
                {
                    let idx = (id.0 - ID_DEMO_TAB_BASE) as usize;
                    let demo = self.active_group.demos()[idx];
                    self.select_demo(demo);
                    self.rebuild(cx.viewport());
                    cx.request_redraw();
                    return;
                }
                _ => {}
            }
        }

        // Đẩy sự kiện vào Primitive Demo đang hoạt động
        let (eff, theme_switch) =
            handle_demo_event(&mut self.stage, self.active_demo, &event, cx.now());
        if let Some(ti) = theme_switch {
            self.switch_theme(ti);
        }
        if !eff.is_empty() {
            self.record_effects(&eff);
            cx.apply_effects(&eff);
            self.rebuild(cx.viewport());
            cx.request_redraw();
        }
    }

    fn paint(&mut self, cx: &mut PaintCx) {
        let bg = self
            .reloader
            .sheet()
            .color("canvas")
            .unwrap_or(Color::from_rgb8(11, 17, 32));
        cx.clear(bg.r, bg.g, bg.b);
        self.tree.paint(cx, self.hovered);
    }

    fn semantics(&self) -> Option<SemanticsTree> {
        Some(self.tree.semantics_tree())
    }
}

fn main() {
    uicraft_runtime::run(
        WindowConfig::new(
            "UICraft Studio — 30 Behaviors · 52 Primitives · Reka Unstyled",
            1180.0,
            700.0,
        )
        .with_min_size(860.0, 540.0),
        StudioApp::new(),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_agent::{ActOutcome, ActStep, AgentAction, AgentTarget, act, snapshot};
    use uicraft_behaviors::SemanticAction;
    use uicraft_runtime::{Scene, TestHarness};

    struct StudioAgent(TestHarness<StudioApp>);

    impl AgentTarget for StudioAgent {
        fn semantics(&self) -> Option<SemanticsTree> {
            self.0.semantics()
        }

        fn perform_semantic_action(&mut self, target: NodeId, action: SemanticAction) {
            self.0.semantic_action(target, action);
        }
    }

    #[test]
    fn all_9_behavior_groups_and_all_47_primitive_demos_pass_aria_audit_and_paint() {
        let vp = Size {
            width: 1180.0,
            height: 700.0,
        };
        let mut harness = TestHarness::new(StudioApp::new(), vp);
        let mut visited = 0usize;

        for &group in BehaviorGroup::ALL {
            harness.app_mut().select_group(group);
            for &demo in group.demos() {
                harness.app_mut().select_demo(demo);
                harness.app_mut().layout(vp);

                // 1. Vẽ ra Scene đảm bảo không panic trên mọi primitive
                let mut scene = Scene::new();
                {
                    let mut pcx = PaintCx::new(vp, &mut scene);
                    harness.app_mut().paint(&mut pcx);
                }
                assert!(!scene.commands().is_empty());

                // 2. Kiểm định WAI-ARIA 1.2 == 0 vi phạm cho từng màn hình!
                let tree = harness.semantics().expect("SemanticsTree");
                let violations = audit_semantics_tree(&tree);
                assert!(
                    violations.is_empty(),
                    "Group {:?} / Demo {:?} có vi phạm WAI-ARIA 1.2: {violations:?}",
                    group,
                    demo
                );
                visited += 1;
            }
        }
        assert_eq!(
            visited, 49,
            "Phải kiểm định đủ 49 màn hình demo phủ 52 primitives (kèm RichText & 100k Rope CodeEditor + Wave 9 Engine Lab)!"
        );
    }

    #[test]
    fn studio_live_theme_switching_and_agent_guardrails_work_end_to_end() {
        let vp = Size {
            width: 1180.0,
            height: 700.0,
        };
        let mut agent = StudioAgent(TestHarness::new(StudioApp::new(), vp));

        // Đổi nóng qua 3 theme (Minimal Dark JSON -> Light Editorial TOML -> High Contrast AAA)
        for (btn, name) in [
            (ID_THEME_1, "Light Editorial"),
            (ID_THEME_2, "High Contrast AAA"),
            (ID_THEME_0, "Minimal Dark"),
        ] {
            agent.0.click_node(btn);
            assert_eq!(agent.0.app().reloader.sheet().name(), Some(name));
        }

        // Chuyển tới nhóm 9 -> AgentGuardrails và kiểm tra secret + off_limits + confirm bằng uicraft-agent!
        agent
            .0
            .app_mut()
            .select_group(BehaviorGroup::ScrollTreeAnim);
        agent
            .0
            .app_mut()
            .select_demo(PrimitiveDemo::AgentGuardrails);
        agent.0.app_mut().layout(vp);

        let snap = snapshot(&agent).unwrap();
        let json = snap.to_json_compact();
        assert!(
            !json.contains("sk-live-secret-999"),
            "Secret guardrail phải che mật khẩu!"
        );
        assert!(
            !json.contains("Internal Admin"),
            "Off-limits guardrail phải ẩn nút Admin!"
        );

        let del_ref = snap
            .components
            .iter()
            .find(|c| c.label == "Delete Prod DB")
            .unwrap()
            .ref_id
            .clone();

        // Chưa xác nhận -> NeedsConfirmation
        let out1 = act(
            &mut agent,
            ActStep {
                ref_id: del_ref.clone(),
                action: AgentAction::Click,
                confirmed: false,
            },
        )
        .unwrap();
        assert!(matches!(out1, ActOutcome::NeedsConfirmation { .. }));
        assert_eq!(agent.0.app().stage.guard_confirm_clicks, 0);

        // Xác nhận confirmed=true -> thực thi thành công!
        let out2 = act(
            &mut agent,
            ActStep {
                ref_id: del_ref,
                action: AgentAction::Click,
                confirmed: true,
            },
        )
        .unwrap();
        assert!(matches!(out2, ActOutcome::Applied { .. }));
        assert_eq!(agent.0.app().stage.guard_confirm_clicks, 1);
    }
}
