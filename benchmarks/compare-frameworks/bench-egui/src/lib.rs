//! Heavy, fair benchmark workloads for `egui 0.37.0` (`1280x720`, 100k×8 table, 500 widgets + tessellate).

pub mod phase1_2;

use egui::{Context, Event, Key, Modifiers, Pos2, RawInput, Rect, ScrollArea, Vec2};

const VP_W: f32 = 1280.0;
const VP_H: f32 = 720.0;

fn viewport_input(events: Vec<Event>) -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(VP_W, VP_H))),
        events,
        ..Default::default()
    }
}

/// 1. Event dispatch: 100 keyboard ArrowDown steps on a 100-item list in `egui`.
pub struct EguiListBench {
    ctx: Context,
    count: usize,
    selected: usize,
}

impl EguiListBench {
    pub fn new(count: usize) -> Self {
        let ctx = Context::default();
        let _ = ctx.run_ui(viewport_input(Vec::new()), |ui| {
            ui.label("warmup");
        });
        Self {
            ctx,
            count,
            selected: 0,
        }
    }

    pub fn step_events(&mut self, steps: usize) -> usize {
        for _ in 0..steps {
            let input = viewport_input(vec![Event::Key {
                key: Key::ArrowDown,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
            let count = self.count;
            let selected = &mut self.selected;
            let _ = self.ctx.run_ui(input, |ui| {
                if ui.input(|i| i.key_pressed(Key::ArrowDown)) {
                    *selected = (*selected + 1) % count;
                }
                egui::CentralPanel::default().show(ui, |ui| {
                    ScrollArea::vertical().show_rows(ui, 24.0, count, |ui, range| {
                        for idx in range {
                            let _ = ui.selectable_label(*selected == idx, format!("Mục #{idx}"));
                        }
                    });
                });
            });
        }
        self.selected
    }
}

/// 2. Virtualized Data Table: 100.000 rows × 8 columns (real text cells + tessellate) in 1280×720.
pub struct EguiVirtualTableBench {
    ctx: Context,
}

impl Default for EguiVirtualTableBench {
    fn default() -> Self {
        Self::new()
    }
}

impl EguiVirtualTableBench {
    pub fn new() -> Self {
        let mut s = Self {
            ctx: Context::default(),
        };
        let _ = s.render_virtual_table_100k_x8();
        s
    }

    pub fn render_virtual_table_100k_x8(&mut self) -> usize {
        let out = self.ctx.run_ui(viewport_input(Vec::new()), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                ScrollArea::vertical().show_rows(ui, 30.0, 100_000, |ui, range| {
                    for row_idx in range {
                        ui.horizontal(|ui| {
                            for col in 0..8 {
                                ui.label(format!("R{row_idx}·C{col}"));
                            }
                        });
                    }
                });
            });
        });
        let prims = self.ctx.tessellate(out.shapes, out.pixels_per_point);
        prims.len()
    }
}

/// 3. Accessibility pipeline: `enable_accesskit()` + 500 widgets -> `accesskit_update`.
pub struct EguiA11yBench {
    ctx: Context,
    checks: Vec<bool>,
    values: Vec<f64>,
}

impl EguiA11yBench {
    pub fn new(widget_count: usize) -> Self {
        let ctx = Context::default();
        ctx.enable_accesskit();
        let _ = ctx.run_ui(viewport_input(Vec::new()), |ui| {
            ui.label("warmup");
        });
        Self {
            ctx,
            checks: vec![false; widget_count],
            values: vec![50.0; widget_count],
        }
    }

    pub fn run_a11y_frame(&mut self) -> usize {
        let count = self.checks.len();
        let checks = &mut self.checks;
        let values = &mut self.values;
        let out = self.ctx.run_ui(viewport_input(Vec::new()), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                for i in 0..count {
                    match i % 3 {
                        0 => {
                            let _ = ui.button(format!("Action {i}"));
                        }
                        1 => {
                            let _ = ui.checkbox(&mut checks[i], format!("Option {i}"));
                        }
                        _ => {
                            let _ = ui.add(
                                egui::Slider::new(&mut values[i], 0.0..=100.0)
                                    .text(format!("Slider {i}")),
                            );
                        }
                    }
                }
            });
        });
        out.platform_output
            .accesskit_update
            .as_ref()
            .map_or(0, |u| u.nodes.len())
    }
}

/// 4. Heavy Dashboard: 500 rounded bordered buttons with Vietnamese labels + CPU tessellate in 1280×720.
pub struct EguiDashboard500Bench {
    ctx: Context,
}

impl Default for EguiDashboard500Bench {
    fn default() -> Self {
        Self::new()
    }
}

impl EguiDashboard500Bench {
    pub fn new() -> Self {
        let mut s = Self {
            ctx: Context::default(),
        };
        let _ = s.render_dashboard_500();
        s
    }

    pub fn render_dashboard_500(&mut self) -> usize {
        let out = self.ctx.run_ui(viewport_input(Vec::new()), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for i in 0..500 {
                        let _ =
                            ui.add_sized([118.0, 34.0], egui::Button::new(format!("Nút #{i:03}")));
                    }
                });
            });
        });
        let primitives = self.ctx.tessellate(out.shapes, out.pixels_per_point);
        primitives.len()
    }
}
