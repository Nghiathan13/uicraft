//! Phase 1.2 — Idiomatic, Best-Practice Benchmark Suite for `egui 0.37.0`.
//!
//! Tối ưu tối đa cho `egui 0.37.0` (dùng `&str` pre-allocated không tạo `String` rác,
//! tận dụng `GalleyCache`, `ScrollArea::show_rows`, `ScrollArea::show_viewport`,
//! `Painter::galley`, `ctx.enable_accesskit()`, và đo đầy đủ `run_ui` + `tessellate`).

use std::time::Instant;

use egui::{
    Button, Color32, Context, CornerRadius, Event, FontId, Key, KeyboardShortcut, Modifiers, Pos2,
    RawInput, Rect, ScrollArea, Stroke, StrokeKind, Vec2,
};

const VP_W: f32 = 1280.0;
const VP_H: f32 = 720.0;

fn viewport_input(events: Vec<Event>, time_s: f64) -> RawInput {
    RawInput {
        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(VP_W, VP_H))),
        time: Some(time_s),
        events,
        ..Default::default()
    }
}

// ============================================================================
// B2: Input Dispatch (100 ArrowDown) + Shortcut Dispatch (100 Ctrl+K)
// ============================================================================

pub fn bench_egui_b2_input_100(samples: usize) -> Vec<f64> {
    let labels: Vec<String> = (0..100).map(|i| format!("Mục #{i}")).collect();
    let ctx = Context::default();
    let mut selected = 0usize;

    let _ = ctx.run_ui(viewport_input(Vec::new(), 0.0), |ui| {
        ui.label("warmup");
    });

    let mut out = Vec::with_capacity(samples);
    let mut t_s = 0.016f64;
    for _ in 0..samples {
        let t0 = Instant::now();
        for _ in 0..100 {
            let input = viewport_input(
                vec![Event::Key {
                    key: Key::ArrowDown,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }],
                t_s,
            );
            t_s += 0.016;
            let _ = ctx.run_ui(input, |ui| {
                if ui.input(|i| i.key_pressed(Key::ArrowDown)) {
                    selected = (selected + 1) % 100;
                }
                egui::CentralPanel::default().show(ui, |ui| {
                    ScrollArea::vertical().show_rows(ui, 24.0, 100, |ui, range| {
                        for idx in range {
                            let _ = ui.selectable_label(selected == idx, labels[idx].as_str());
                        }
                    });
                });
            });
        }
        let _ = std::hint::black_box(selected);
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

pub fn bench_egui_b2_shortcut_100(samples: usize) -> Vec<f64> {
    let ctx = Context::default();
    let shortcut = KeyboardShortcut::new(Modifiers::CTRL, Key::K);
    let mut hits = 0usize;

    let _ = ctx.run_ui(viewport_input(Vec::new(), 0.0), |ui| {
        ui.label("warmup");
    });

    let mut out = Vec::with_capacity(samples);
    let mut t_s = 0.016f64;
    for _ in 0..samples {
        let t0 = Instant::now();
        for _ in 0..100 {
            let input = viewport_input(
                vec![Event::Key {
                    key: Key::K,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::CTRL,
                }],
                t_s,
            );
            t_s += 0.016;
            let _ = ctx.run_ui(input, |ui| {
                if ui.input_mut(|i| i.consume_shortcut(&shortcut)) {
                    hits += 1;
                }
            });
        }
        let _ = std::hint::black_box(hits);
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

// ============================================================================
// B3: Dashboard Full Redraw (500 & 2,000 widgets — 100% dynamic mutation)
// ============================================================================

pub fn bench_egui_b3_dashboard_full(count: usize, samples: usize) -> Vec<f64> {
    let labels_a: Vec<String> = (0..count).map(|i| format!("Nút #{i:04}")).collect();
    let labels_b: Vec<String> = (0..count).map(|i| format!("Mục #{i:04}")).collect();
    let ctx = Context::default();

    let run_once = |labels: &[String], flip: usize, time_s: f64| -> usize {
        let out = ctx.run_ui(viewport_input(Vec::new(), time_s), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (i, lbl) in labels.iter().enumerate() {
                        let fill = if (i + flip) % 2 == 0 {
                            Color32::from_rgb(30, 58, 138)
                        } else {
                            Color32::from_rgb(30, 41, 59)
                        };
                        let btn = Button::new(lbl.as_str())
                            .fill(fill)
                            .stroke(Stroke::new(1.5, Color32::from_rgb(71, 85, 105)))
                            .corner_radius(CornerRadius::same(8));
                        let _ = ui.add_sized([118.0, 34.0], btn);
                    }
                });
            });
        });
        let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
        prims.len()
    };

    // Warmup
    let _ = run_once(&labels_a, 0, 0.0);

    let mut out = Vec::with_capacity(samples);
    for step in 1..=samples {
        let labels = if step % 2 == 0 { &labels_a } else { &labels_b };
        let t0 = Instant::now();
        let n = run_once(labels, step % 2, step as f64 * 0.016);
        let _ = std::hint::black_box(n);
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

// ============================================================================
// B4: Partial Single-Widget Update (500 / 2,000 / 5,000 widgets)
// ============================================================================

pub fn bench_egui_b4_partial(count: usize, samples: usize) -> Vec<f64> {
    let labels: Vec<String> = (0..count).map(|i| format!("Nút #{i:04}")).collect();
    let ctx = Context::default();

    let run_once = |hovered: Option<usize>, time_s: f64| -> usize {
        let out = ctx.run_ui(viewport_input(Vec::new(), time_s), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    for (i, lbl) in labels.iter().enumerate() {
                        let fill = if hovered == Some(i) {
                            Color32::from_rgb(59, 130, 246)
                        } else if i % 2 == 0 {
                            Color32::from_rgb(30, 58, 138)
                        } else {
                            Color32::from_rgb(30, 41, 59)
                        };
                        let btn = Button::new(lbl.as_str())
                            .fill(fill)
                            .stroke(Stroke::new(1.5, Color32::from_rgb(71, 85, 105)))
                            .corner_radius(CornerRadius::same(8));
                        let _ = ui.add_sized([118.0, 34.0], btn);
                    }
                });
            });
        });
        let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
        prims.len()
    };

    let _ = run_once(None, 0.0);
    let target = (count / 2).min(40);

    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let hovered = if step % 2 == 0 { Some(target) } else { None };
        let t0 = Instant::now();
        let n = run_once(hovered, (step + 1) as f64 * 0.016);
        let _ = std::hint::black_box(n);
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

// ============================================================================
// B5: Virtualized Table 100,000 × 8 with Active Scrolling (`ScrollArea::show_rows`)
// ============================================================================

pub fn bench_egui_b5_vtable_100k_scroll(samples: usize) -> Vec<f64> {
    let ctx = Context::default();
    let row_h = 30.0f32;
    let total_rows = 100_000usize;

    let run_at = |target_row: usize, time_s: f64| -> usize {
        let offset_y = target_row as f32 * row_h;
        let out = ctx.run_ui(viewport_input(Vec::new(), time_s), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                ScrollArea::vertical()
                    .vertical_scroll_offset(offset_y)
                    .show_rows(ui, row_h, total_rows, |ui, range| {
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
        let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
        prims.len()
    };

    let _ = run_at(0, 0.0);
    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let target_row = (step * 47) % 99_000;
        let t0 = Instant::now();
        let n = run_at(target_row, (step + 1) as f64 * 0.016);
        let _ = std::hint::black_box(n);
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

// ============================================================================
// B6: Variable-Height Virtualized List (10,000 items via `ScrollArea::show_viewport`)
// ============================================================================

pub fn bench_egui_b6_varlist_10k(samples: usize) -> Vec<f64> {
    let count = 10_000usize;
    let labels: Vec<String> = (0..count)
        .map(|i| format!("Tin nhắn #{i:05} — Chiều cao biến thiên"))
        .collect();
    let mut prefix = Vec::with_capacity(count + 1);
    prefix.push(0.0f32);
    let mut acc = 0.0f32;
    for i in 0..count {
        let h = match i % 3 {
            0 => 32.0,
            1 => 56.0,
            _ => 88.0,
        };
        acc += h;
        prefix.push(acc);
    }

    let ctx = Context::default();
    let font = FontId::proportional(13.0);
    let text_color = Color32::from_rgb(226, 232, 240);
    let border = Stroke::new(1.0, Color32::from_rgb(51, 65, 85));

    let run_at = |item_ix: usize, time_s: f64| -> usize {
        let offset_y = prefix[item_ix];
        let out = ctx.run_ui(viewport_input(Vec::new(), time_s), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                ScrollArea::vertical()
                    .vertical_scroll_offset(offset_y)
                    .show_viewport(ui, |ui, viewport| {
                        let (response, painter) =
                            ui.allocate_painter(Vec2::new(VP_W, acc), egui::Sense::hover());
                        let origin = response.rect.min;
                        let y0 = viewport.min.y;
                        let y1 = viewport.max.y + 64.0;
                        let start = prefix.partition_point(|&p| p <= y0).saturating_sub(1);
                        let end = prefix.partition_point(|&p| p < y1).min(count);
                        for ix in start..end {
                            let top = prefix[ix];
                            let h = prefix[ix + 1] - top;
                            let r = Rect::from_min_size(
                                Pos2::new(origin.x, origin.y + top),
                                Vec2::new(VP_W, h),
                            );
                            let bg = if ix % 2 == 0 {
                                Color32::from_rgb(30, 41, 59)
                            } else {
                                Color32::from_rgb(24, 33, 47)
                            };
                            painter.rect_filled(r, CornerRadius::ZERO, bg);
                            painter.rect_stroke(r, CornerRadius::ZERO, border, StrokeKind::Inside);
                            let g = painter.layout_no_wrap(
                                labels[ix].clone(),
                                font.clone(),
                                text_color,
                            );
                            painter.galley(Pos2::new(r.min.x + 12.0, r.min.y + 6.0), g, text_color);
                        }
                    });
            });
        });
        let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
        prims.len()
    };

    let _ = run_at(0, 0.0);
    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let item_ix = (step * 37) % 9_800;
        let t0 = Instant::now();
        let n = run_at(item_ix, (step + 1) as f64 * 0.016);
        let _ = std::hint::black_box(n);
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

// ============================================================================
// B7: 100k-Line Code Editor (`egui` Idiomatic Painter + GalleyCache)
//     + Probe: `egui::TextEdit::multiline` on 10,000-line flat String
// ============================================================================

#[derive(Debug, Clone)]
pub struct EguiEditorSamples {
    pub typing_us: Vec<f64>,
    pub caret_blink_us: Vec<f64>,
    pub scroll_us: Vec<f64>,
}

pub fn bench_egui_b7_editor_100k_painter(samples: usize) -> EguiEditorSamples {
    use std::fmt::Write;

    let mut lines: Vec<String> = (0..100_000usize)
        .map(|i| {
            let mut s = String::with_capacity(64);
            let _ = write!(
                s,
                "pub fn item_{i:06}(val: u64) -> u64 {{ val + {i} }} // Dòng #{i}"
            );
            s
        })
        .collect();

    let ctx = Context::default();
    let font = FontId::monospace(13.0);
    let text_color = Color32::from_rgb(248, 250, 252);
    let gutter_color = Color32::from_rgb(100, 116, 139);
    let bg_color = Color32::from_rgb(15, 23, 42);
    let gutter_bg = Color32::from_rgb(17, 24, 39);
    let active_bg = Color32::from_rgb(30, 41, 59);
    let caret_color = Color32::from_rgb(56, 189, 248);

    let draw_editor = |lines: &[String], top_line: usize, caret_on: bool, time_s: f64| -> usize {
        let start = top_line.min(lines.len().saturating_sub(36));
        let end = (start + 36).min(lines.len());
        let active_line = start + 10;
        let out = ctx.run_ui(viewport_input(Vec::new(), time_s), |ui| {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE)
                .show(ui, |ui| {
                    let (resp, painter) =
                        ui.allocate_painter(Vec2::new(VP_W, VP_H), egui::Sense::hover());
                    let r = resp.rect;
                    painter.rect_filled(r, CornerRadius::ZERO, bg_color);
                    painter.rect_filled(
                        Rect::from_min_size(r.min, Vec2::new(64.0, r.height())),
                        CornerRadius::ZERO,
                        gutter_bg,
                    );
                    for (row, line_idx) in (start..end).enumerate() {
                        let y = r.min.y + row as f32 * 20.0;
                        if line_idx == active_line {
                            painter.rect_filled(
                                Rect::from_min_size(Pos2::new(r.min.x, y), Vec2::new(VP_W, 20.0)),
                                CornerRadius::ZERO,
                                active_bg,
                            );
                        }
                        let g_num = painter.layout_no_wrap(
                            format!("{}", line_idx + 1),
                            font.clone(),
                            gutter_color,
                        );
                        painter.galley(Pos2::new(r.min.x + 8.0, y + 2.0), g_num, gutter_color);

                        let g_code = painter.layout_no_wrap(
                            lines[line_idx].clone(),
                            font.clone(),
                            text_color,
                        );
                        painter.galley(Pos2::new(r.min.x + 72.0, y + 2.0), g_code, text_color);

                        if line_idx == active_line && caret_on {
                            painter.rect_filled(
                                Rect::from_min_size(
                                    Pos2::new(r.min.x + 160.0, y + 1.0),
                                    Vec2::new(2.0, 18.0),
                                ),
                                CornerRadius::ZERO,
                                caret_color,
                            );
                        }
                    }
                });
        });
        let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
        prims.len()
    };

    // Warmup
    let _ = draw_editor(&lines, 50_000, true, 0.0);

    let mut t_s = 0.016f64;
    let mut typing_us = Vec::with_capacity(samples);
    for i in 0..samples {
        let t0 = Instant::now();
        if i % 2 == 0 {
            lines[50_010].push('a');
        } else {
            lines[50_010].pop();
        }
        let n = draw_editor(&lines, 50_000, true, t_s);
        let _ = std::hint::black_box(n);
        typing_us.push(t0.elapsed().as_secs_f64() * 1e6);
        t_s += 0.016;
    }

    let mut caret_blink_us = Vec::with_capacity(samples);
    for i in 0..samples {
        let t0 = Instant::now();
        let n = draw_editor(&lines, 50_000, i % 2 == 0, t_s);
        let _ = std::hint::black_box(n);
        caret_blink_us.push(t0.elapsed().as_secs_f64() * 1e6);
        t_s += 0.016;
    }

    let mut scroll_us = Vec::with_capacity(samples);
    for i in 0..samples {
        let top = 10_000 + (i * 3) % 80_000;
        let t0 = Instant::now();
        let n = draw_editor(&lines, top, true, t_s);
        let _ = std::hint::black_box(n);
        scroll_us.push(t0.elapsed().as_secs_f64() * 1e6);
        t_s += 0.016;
    }

    EguiEditorSamples {
        typing_us,
        caret_blink_us,
        scroll_us,
    }
}

/// Probe thực tế widget có sẵn `egui::TextEdit::multiline` trên tài liệu 1,000 dòng (flat `String`).
pub fn bench_egui_b7_textedit_1k_probe(samples: usize) -> Vec<f64> {
    use std::fmt::Write;
    let mut doc = String::with_capacity(1_000 * 64);
    for i in 0..1_000usize {
        let _ = writeln!(
            doc,
            "pub fn item_{i:06}(val: u64) -> u64 {{ val + {i} }} // Dòng #{i}"
        );
    }
    let ctx = Context::default();
    let run_frame = |text: &mut String, time_s: f64| -> usize {
        let out = ctx.run_ui(viewport_input(Vec::new(), time_s), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(text)
                            .code_editor()
                            .desired_width(f32::INFINITY),
                    );
                });
            });
        });
        ctx.tessellate(out.shapes, out.pixels_per_point).len()
    };

    let _ = run_frame(&mut doc, 0.0);
    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let t0 = Instant::now();
        if step % 2 == 0 {
            doc.push('a');
        } else {
            doc.pop();
        }
        let n = run_frame(&mut doc, (step + 1) as f64 * 0.016);
        let _ = std::hint::black_box(n);
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

// ============================================================================
// B8: Real `AccessKit` Generation (`100` & `500` Controls)
// ============================================================================

pub fn bench_egui_b8_a11y(count: usize, samples: usize) -> (Vec<f64>, usize) {
    let labels: Vec<String> = (0..count).map(|i| format!("Control #{i:03}")).collect();
    let mut checks = vec![false; count];
    let mut values = vec![50.0f64; count];

    let ctx = Context::default();
    ctx.enable_accesskit();
    let _ = ctx.run_ui(viewport_input(Vec::new(), 0.0), |ui| {
        ui.label("warmup");
    });

    let mut node_count = 0usize;
    let mut out = Vec::with_capacity(samples);
    for step in 1..=samples {
        let t0 = Instant::now();
        let frame_out = ctx.run_ui(viewport_input(Vec::new(), step as f64 * 0.016), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                for i in 0..count {
                    match i % 3 {
                        0 => {
                            let _ = ui.button(labels[i].as_str());
                        }
                        1 => {
                            checks[i] = (i + step) % 2 == 0;
                            let _ = ui.checkbox(&mut checks[i], labels[i].as_str());
                        }
                        _ => {
                            values[i] = ((i + step) % 100) as f64;
                            let _ = ui.add(
                                egui::Slider::new(&mut values[i], 0.0..=100.0)
                                    .text(labels[i].as_str()),
                            );
                        }
                    }
                }
            });
        });
        node_count = frame_out
            .platform_output
            .accesskit_update
            .as_ref()
            .map_or(0, |u| u.nodes.len());
        let _ = std::hint::black_box(&frame_out.platform_output.accesskit_update);
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    (out, node_count)
}

// ============================================================================
// B9: 100 Concurrent Springs & 500-Node Tree Churn (egui's home turf!)
// ============================================================================

pub fn bench_egui_b9_springs_100(samples: usize) -> Vec<f64> {
    let ctx = Context::default();
    let mut offsets = vec![0.0f32; 100];
    let mut velocities = vec![0.0f32; 100];
    let bg = Color32::from_rgb(15, 23, 42);
    let fill = Color32::from_rgb(37, 99, 235);

    let _ = ctx.run_ui(viewport_input(Vec::new(), 0.0), |ui| {
        ui.label("warmup");
    });

    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let target = if (step / 30) % 2 == 0 {
            24.0f32
        } else {
            0.0f32
        };
        let t0 = Instant::now();
        let dt = 0.008f32;
        for i in 0..100 {
            let f = -300.0 * (offsets[i] - target) - 28.0 * velocities[i];
            velocities[i] += f * dt;
            offsets[i] += velocities[i] * dt;
        }
        let frame_out = ctx.run_ui(
            viewport_input(Vec::new(), (step + 1) as f64 * 0.008),
            |ui| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ui, |ui| {
                        let (resp, painter) =
                            ui.allocate_painter(Vec2::new(VP_W, VP_H), egui::Sense::hover());
                        painter.rect_filled(resp.rect, CornerRadius::ZERO, bg);
                        for (i, &ox) in offsets.iter().enumerate() {
                            let row = (i / 10) as f32;
                            let col = (i % 10) as f32;
                            let r = Rect::from_min_size(
                                Pos2::new(
                                    resp.rect.min.x + col * 120.0 + ox,
                                    resp.rect.min.y + row * 68.0 + 12.0,
                                ),
                                Vec2::new(90.0, 44.0),
                            );
                            painter.rect_filled(r, CornerRadius::same(8), fill);
                        }
                    });
            },
        );
        let prims = ctx.tessellate(frame_out.shapes, frame_out.pixels_per_point);
        let _ = std::hint::black_box(prims.len());
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}

pub fn bench_egui_b9_tree_churn_500(samples: usize) -> Vec<f64> {
    let labels: Vec<String> = (0..500).map(|i| format!("Item #{i:03}")).collect();
    let ctx = Context::default();

    let run_mode = |mode_a: bool, time_s: f64| -> usize {
        let out = ctx.run_ui(viewport_input(Vec::new(), time_s), |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                if mode_a {
                    ui.horizontal_wrapped(|ui| {
                        for lbl in &labels {
                            let btn = Button::new(lbl.as_str())
                                .fill(Color32::from_rgb(30, 58, 138))
                                .corner_radius(CornerRadius::same(6));
                            let _ = ui.add_sized([110.0, 30.0], btn);
                        }
                    });
                } else {
                    for row in 0..25 {
                        ui.horizontal(|ui| {
                            for col in 0..20 {
                                let idx = row * 20 + col;
                                let btn = Button::new(labels[idx].as_str())
                                    .fill(Color32::from_rgb(30, 41, 59))
                                    .corner_radius(CornerRadius::same(4));
                                let _ = ui.add_sized([62.0, 26.0], btn);
                            }
                        });
                    }
                }
            });
        });
        ctx.tessellate(out.shapes, out.pixels_per_point).len()
    };

    let _ = run_mode(true, 0.0);
    let mut out = Vec::with_capacity(samples);
    for step in 0..samples {
        let t0 = Instant::now();
        let n = run_mode(step % 2 == 0, (step + 1) as f64 * 0.016);
        let _ = std::hint::black_box(n);
        out.push(t0.elapsed().as_secs_f64() * 1e6);
    }
    out
}
