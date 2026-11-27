//! Nhóm 7 (Grid & Calendar — 4 tabs), Nhóm 8 (DnD & Files — 3 tabs) và Nhóm 9 (Scroll, Tree, Animation & Agent — 7 tabs).

use uicraft_behaviors::{
    ContainerId, DropPosition, DropTarget, Effect, InputEvent, Key, NodeId, PointerButton, Rect,
    Role, SemanticsNode, TimerId, Timestamp,
};
use uicraft_primitives::{DroppedFile, MeterStatus, SortDirection};
use uicraft_runtime::{Color, PartSpec, TextStyle, UnstyledTree};

use crate::catalog::PrimitiveDemo;
use crate::demos::{chip_style, part_state, place_label, place_part, place_semantics_container};
use crate::state::*;

pub fn build(
    s: &mut DemoStage,
    demo: PrimitiveDemo,
    tree: &mut UnstyledTree,
    pal: &ThemePalette,
    r: Rect,
) {
    let x = r.x + 20.0;
    let y = r.y + 18.0;

    match demo {
        PrimitiveDemo::Calendar => {
            let cal_r = Rect {
                x,
                y,
                width: 320.0,
                height: 220.0,
            };
            let (vy, vm) = s.calendar.viewed_month();
            let title = format!("Tháng {:02}/{:04}", vm, vy);
            place_label(
                tree,
                NodeId(7901),
                Rect {
                    x,
                    y,
                    width: 200.0,
                    height: 24.0,
                },
                title.clone(),
                pal.fg,
                14.0,
                true,
            );
            let cells = s.calendar.month_cells();
            let nodes = s.calendar.semantics_nodes(ID_CALENDAR, title, |id| {
                if let Some((d, row, col)) = cells.iter().find(|(d, _, _)| d.to_node_id() == id) {
                    let _ = d;
                    Rect {
                        x: x + *col as f64 * 42.0,
                        y: y + 30.0 + *row as f64 * 32.0,
                        width: 38.0,
                        height: 28.0,
                    }
                } else {
                    cal_r
                }
            });
            for n in nodes {
                if matches!(n.role, Role::Grid | Role::GridRow) {
                    place_semantics_container(tree, n, cal_r);
                } else {
                    let b = n.bounds;
                    let sel = n.selected == Some(true);
                    let day_txt = uicraft_primitives::CalendarDate::from_node_id(n.id)
                        .map(|d| d.day.to_string())
                        .unwrap_or_else(|| n.label.to_string());
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .interactive(true)
                            .text(day_txt)
                            .semantics(n)
                            .style(chip_style(pal, sel)),
                        b,
                    );
                }
            }
        }

        PrimitiveDemo::DatePicker => {
            let trig_r = Rect {
                x,
                y,
                width: 220.0,
                height: 38.0,
            };
            let pop_r = Rect {
                x,
                y: y + 44.0,
                width: 310.0,
                height: 200.0,
            };
            let cells = s.date_picker.calendar().month_cells();
            let nodes = s
                .date_picker
                .semantics_nodes("Release Date", ID_DP_CAL, |id| {
                    if id == ID_DP_TRIG {
                        trig_r
                    } else if let Some((_, row, col)) =
                        cells.iter().find(|(d, _, _)| d.to_node_id() == id)
                    {
                        Rect {
                            x: pop_r.x + 8.0 + *col as f64 * 42.0,
                            y: pop_r.y + 8.0 + *row as f64 * 30.0,
                            width: 38.0,
                            height: 26.0,
                        }
                    } else {
                        pop_r
                    }
                });
            for n in nodes {
                if n.id == ID_DP_TRIG {
                    let lbl = format!("Date: {} ▼", s.date_picker.formatted_value());
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .interactive(true)
                            .text(lbl)
                            .semantics(n)
                            .style(pal.input_style.clone()),
                        trig_r,
                    );
                } else if n.id == ID_DP_POP {
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .z_index(20)
                            .semantics(n)
                            .style(pal.dialog_style.clone()),
                        pop_r,
                    );
                } else if matches!(n.role, Role::Grid | Role::GridRow) {
                    place_part(tree, PartSpec::new(n.id).z_index(21).semantics(n), pop_r);
                } else {
                    let b = n.bounds;
                    let sel = n.selected == Some(true);
                    let day_txt = uicraft_primitives::CalendarDate::from_node_id(n.id)
                        .map(|d| d.day.to_string())
                        .unwrap_or_default();
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .z_index(22)
                            .interactive(true)
                            .text(day_txt)
                            .semantics(n)
                            .style(chip_style(pal, sel)),
                        b,
                    );
                }
            }
        }

        PrimitiveDemo::DateRangePicker => {
            let trig_r = Rect {
                x,
                y,
                width: 290.0,
                height: 38.0,
            };
            let pop_r = Rect {
                x,
                y: y + 44.0,
                width: 310.0,
                height: 200.0,
            };
            let nodes = s.date_range.semantics_nodes("Sprint Range", trig_r, pop_r);
            for n in nodes {
                if n.id == ID_DRP_TRIG {
                    let val = s.date_range.formatted_value();
                    let lbl = if val.is_empty() {
                        "Chọn khoảng ngày ▼".into()
                    } else {
                        format!("{val} ▼")
                    };
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .interactive(true)
                            .text(lbl)
                            .semantics(n)
                            .style(pal.input_style.clone()),
                        trig_r,
                    );
                } else {
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .z_index(20)
                            .semantics(n)
                            .style(pal.dialog_style.clone()),
                        pop_r,
                    );
                }
            }
            if s.date_range.is_open() {
                let preview = s.date_range.preview_range();
                for (d, row, col) in s.date_range.calendar().month_cells() {
                    let in_range = preview.is_some_and(|(a, b)| d >= a && d <= b);
                    let cr = Rect {
                        x: pop_r.x + 8.0 + col as f64 * 42.0,
                        y: pop_r.y + 8.0 + row as f64 * 30.0,
                        width: 38.0,
                        height: 26.0,
                    };
                    place_part(
                        tree,
                        PartSpec::new(d.to_node_id())
                            .z_index(22)
                            .interactive(true)
                            .text(d.day.to_string())
                            .style(chip_style(pal, in_range)),
                        cr,
                    );
                }
            }
        }

        PrimitiveDemo::DataGrid => {
            s.grid_rect = Rect {
                x,
                y,
                width: 490.0,
                height: 240.0,
            };
            let sort = s.data_grid.sort_state();
            let vis = s.data_grid.visible_row_range(210.0, 0);
            let cols: Vec<(NodeId, String, f64)> = s
                .data_grid
                .columns()
                .iter()
                .map(|c| (c.id, c.label.to_string(), c.width))
                .collect();
            let nodes = s.data_grid.semantics_nodes(
                "100k Virtual DataGrid",
                s.grid_rect,
                210.0,
                |row| NodeId(7200 + row as u64),
                |row, ci| NodeId(7400 + (row as u64) * 10 + ci as u64),
                |row, ci| match ci {
                    0 => format!("#{}", row + 1).into(),
                    1 => format!("Item Row {:06}", row + 1).into(),
                    2 => "uicraft-primitives".into(),
                    _ => "Ready".into(),
                },
            );
            for n in nodes {
                if matches!(n.role, Role::Grid | Role::GridRow) {
                    place_semantics_container(tree, n, s.grid_rect);
                } else if n.role == Role::ColumnHeader {
                    if let Some(ci) = cols.iter().position(|(id, _, _)| *id == n.id) {
                        let bx = x + cols[..ci].iter().map(|c| c.2).sum::<f64>();
                        let arrow = match sort {
                            Some(st) if st.column_index == ci => match st.direction {
                                SortDirection::Ascending => " ▲",
                                SortDirection::Descending => " ▼",
                                SortDirection::None => "",
                            },
                            _ => "",
                        };
                        let hr = Rect {
                            x: bx,
                            y,
                            width: cols[ci].2 - 2.0,
                            height: 30.0,
                        };
                        place_part(
                            tree,
                            PartSpec::new(n.id)
                                .interactive(true)
                                .text(format!("{}{arrow}", cols[ci].1))
                                .semantics(n)
                                .style(chip_style(pal, !arrow.is_empty())),
                            hr,
                        );
                    } else {
                        place_semantics_container(tree, n, s.grid_rect);
                    }
                } else {
                    let encoded = n.id.0.saturating_sub(7400);
                    let row = (encoded / 10) as usize;
                    let ci = (encoded % 10) as usize;
                    let bx = x + cols.get(..ci).map_or(0.0, |s| s.iter().map(|c| c.2).sum());
                    let cw = cols.get(ci).map_or(100.0, |c| c.2);
                    let rel = row.saturating_sub(vis.start) as f64;
                    let b = Rect {
                        x: bx,
                        y: y + 32.0 + rel * 28.0,
                        width: cw - 2.0,
                        height: 26.0,
                    };
                    let sel = n.selected == Some(true);
                    let lbl = n.label.clone();
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .interactive(true)
                            .text(lbl)
                            .semantics(n)
                            .style(chip_style(pal, sel)),
                        b,
                    );
                }
            }
        }

        PrimitiveDemo::SortableList => {
            let list_r = Rect {
                x,
                y,
                width: 360.0,
                height: 170.0,
            };
            let item_rs: Vec<Rect> = (0..s.sortable.order().len())
                .map(|i| Rect {
                    x,
                    y: y + i as f64 * 40.0,
                    width: 360.0,
                    height: 34.0,
                })
                .collect();
            let nodes = s
                .sortable
                .semantics_nodes("Architecture Stack", list_r, &item_rs);
            for n in nodes {
                if n.id == ID_SORTABLE {
                    place_semantics_container(tree, n, list_r);
                } else {
                    let b = n.bounds;
                    let active = s.sortable.active_item() == Some(n.id);
                    let lbl = format!("⋮⋮ {}", n.label);
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .interactive(true)
                            .text(lbl)
                            .semantics(n)
                            .style(chip_style(pal, active)),
                        b,
                    );
                }
            }
        }

        PrimitiveDemo::KanbanBoard => {
            let board_r = Rect {
                x,
                y,
                width: 495.0,
                height: 180.0,
            };
            let col_rs = [
                Rect {
                    x,
                    y,
                    width: 158.0,
                    height: 170.0,
                },
                Rect {
                    x: x + 168.0,
                    y,
                    width: 158.0,
                    height: 170.0,
                },
                Rect {
                    x: x + 336.0,
                    y,
                    width: 158.0,
                    height: 170.0,
                },
            ];
            let nodes = s.kanban.semantics_nodes("Sprint Kanban", board_r, &col_rs);
            for (ci, col) in s.kanban.columns().iter().enumerate() {
                place_part(
                    tree,
                    PartSpec::new(NodeId(8900 + ci as u64)).style(pal.card_style.clone()),
                    col_rs[ci],
                );
                place_label(
                    tree,
                    NodeId(8910 + ci as u64),
                    Rect {
                        x: col_rs[ci].x + 8.0,
                        y: col_rs[ci].y + 6.0,
                        width: 140.0,
                        height: 22.0,
                    },
                    format!("{} ({})", col.title, col.cards.len()),
                    pal.fg,
                    13.0,
                    true,
                );
            }
            for n in nodes {
                if matches!(n.role, Role::Group | Role::Region) {
                    place_semantics_container(tree, n, board_r);
                } else {
                    // Tìm vị trí cột & chỉ số thẻ
                    let mut card_r = board_r;
                    for (ci, col) in s.kanban.columns().iter().enumerate() {
                        if let Some(idx) = col.cards.iter().position(|c| c.id == n.id) {
                            card_r = Rect {
                                x: col_rs[ci].x + 8.0,
                                y: col_rs[ci].y + 34.0 + idx as f64 * 40.0,
                                width: 142.0,
                                height: 34.0,
                            };
                        }
                    }
                    let sel = s.kanban.focused_card() == Some(n.id);
                    let lbl = n.label.clone();
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .z_index(2)
                            .interactive(true)
                            .text(lbl)
                            .semantics(n)
                            .style(chip_style(pal, sel)),
                        card_r,
                    );
                }
            }
            place_part(
                tree,
                PartSpec::new(ID_KANBAN_MOVE_BTN)
                    .interactive(true)
                    .text("Move First Todo → Done")
                    .semantics(SemanticsNode::new(
                        ID_KANBAN_MOVE_BTN,
                        Role::Button,
                        "Move First Todo to Done",
                    ))
                    .style(pal.btn_style.clone()),
                Rect {
                    x,
                    y: y + 186.0,
                    width: 220.0,
                    height: 36.0,
                },
            );
        }

        PrimitiveDemo::FileDropZone => {
            let zone_r = Rect {
                x,
                y,
                width: 460.0,
                height: 110.0,
            };
            let trig_r = Rect {
                x: x + 14.0,
                y: y + 14.0,
                width: 220.0,
                height: 36.0,
            };
            let nodes = s.drop_zone.semantics_nodes("Upload Assets", zone_r, trig_r);
            place_part(
                tree,
                PartSpec::new(NodeId(8920)).style(pal.card_style.clone()),
                zone_r,
            );
            let mut fi = 0usize;
            for n in nodes {
                if n.id == ID_DROP_ZONE {
                    place_semantics_container(tree, n, zone_r);
                } else if n.id == ID_DROP_TRIG {
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .z_index(2)
                            .interactive(true)
                            .text("Choose or Drop Files")
                            .semantics(n)
                            .style(pal.btn_style.clone()),
                        trig_r,
                    );
                } else {
                    let fr = Rect {
                        x: x + 14.0 + fi as f64 * 110.0,
                        y: y + 62.0,
                        width: 102.0,
                        height: 30.0,
                    };
                    fi += 1;
                    let lbl = n.label.clone();
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .z_index(2)
                            .interactive(true)
                            .text(lbl)
                            .semantics(n)
                            .style(chip_style(pal, true)),
                        fr,
                    );
                }
            }
            place_part(
                tree,
                PartSpec::new(ID_DROP_SIM_GOOD)
                    .interactive(true)
                    .text("+ Drop theme.toml (Valid)")
                    .semantics(SemanticsNode::new(
                        ID_DROP_SIM_GOOD,
                        Role::Button,
                        "Simulate Valid Drop",
                    ))
                    .style(chip_style(pal, false)),
                Rect {
                    x,
                    y: y + 124.0,
                    width: 200.0,
                    height: 34.0,
                },
            );
            place_part(
                tree,
                PartSpec::new(ID_DROP_SIM_BAD)
                    .interactive(true)
                    .text("+ Drop virus.exe (Reject)")
                    .semantics(SemanticsNode::new(
                        ID_DROP_SIM_BAD,
                        Role::Button,
                        "Simulate Invalid Drop",
                    ))
                    .style(chip_style(pal, false)),
                Rect {
                    x: x + 212.0,
                    y: y + 124.0,
                    width: 200.0,
                    height: 34.0,
                },
            );
            place_label(
                tree,
                NodeId(8921),
                Rect {
                    x,
                    y: y + 168.0,
                    width: 460.0,
                    height: 24.0,
                },
                format!(
                    "Hợp lệ: {} · Bị từ chối gần nhất: {}",
                    s.drop_zone.accepted().len(),
                    s.drop_zone.last_rejected().len()
                ),
                pal.fg_muted,
                13.0,
                false,
            );
        }

        PrimitiveDemo::ScrollArea => {
            let vp_r = Rect {
                x,
                y,
                width: 460.0,
                height: 210.0,
            };
            let bar_r = Rect {
                x: x + 466.0,
                y,
                width: 12.0,
                height: 210.0,
            };
            let nodes = s
                .scroll_area
                .semantics_nodes("Virtual 200 Rows", vp_r, bar_r);
            for n in nodes {
                let b = n.bounds;
                place_semantics_container(tree, n, b);
            }
            let vis = s.scroll_area.visible_range(200, 28.0, 210.0, 0);
            let fg = pal.fg;
            let surface = pal.surface_hover;
            let accent = pal.accent;
            let offset_y = s.scroll_area.offset_y();
            let thumb = s.scroll_area.vertical_thumb(210.0);
            place_part(
                tree,
                PartSpec::new(NodeId(9901))
                    .interactive(true)
                    .render_slot(move |cx, rect, _| {
                        cx.push_rounded_clip(rect, 8.0);
                        cx.fill_rounded_rect(rect, 8.0, surface);
                        for row in vis.clone() {
                            let ry = rect.y + (row as f64 * 28.0) - offset_y;
                            cx.draw_text_left(
                                Rect {
                                    x: rect.x + 12.0,
                                    y: ry,
                                    width: rect.width - 24.0,
                                    height: 26.0,
                                },
                                &format!("Virtual Row #{:03} — O(1) slice", row + 1),
                                TextStyle::new(13.0, (fg.r, fg.g, fg.b)),
                            );
                        }
                        cx.pop_clip();
                        if let Some((ty, th)) = thumb {
                            cx.fill_rounded_rect(
                                Rect {
                                    x: rect.x + rect.width + 6.0,
                                    y: rect.y + ty,
                                    width: 10.0,
                                    height: th.max(20.0),
                                },
                                5.0,
                                accent,
                            );
                        }
                    }),
                vp_r,
            );
        }

        PrimitiveDemo::Tree => {
            let tree_r = Rect {
                x,
                y,
                width: 380.0,
                height: 190.0,
            };
            let visible = s.tree.visible_rows();
            let nodes = s.tree.semantics_nodes(
                ID_TREE,
                "Workspace Explorer",
                |id| {
                    visible
                        .iter()
                        .find(|r| r.id == id)
                        .map_or("Node".into(), |r| r.label.clone().into())
                },
                |id| {
                    let pos = visible.iter().position(|r| r.id == id).unwrap_or(0) as f64;
                    Rect {
                        x,
                        y: y + pos * 34.0,
                        width: 360.0,
                        height: 30.0,
                    }
                },
            );
            for n in nodes {
                if n.id == ID_TREE {
                    place_semantics_container(tree, n, tree_r);
                } else {
                    let b = n.bounds;
                    let row = visible.iter().find(|r| r.id == n.id);
                    let indent = row.map_or(0.0, |r| r.depth as f64 * 18.0);
                    let icon = row.map_or("•", |r| {
                        if r.has_children {
                            if r.is_expanded { "▼" } else { "▶" }
                        } else {
                            "·"
                        }
                    });
                    let sel = n.selected == Some(true);
                    let lbl = format!("{icon} {}", n.label);
                    let r_ind = Rect {
                        x: b.x + indent,
                        y: b.y,
                        width: (b.width - indent).max(120.0),
                        height: b.height,
                    };
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .interactive(true)
                            .text(lbl)
                            .semantics(n)
                            .style(chip_style(pal, sel)),
                        r_ind,
                    );
                }
            }
        }

        PrimitiveDemo::Pagination => {
            let nav_r = Rect {
                x,
                y,
                width: 480.0,
                height: 40.0,
            };
            let idx = std::cell::Cell::new(0usize);
            let nodes = s.pagination.semantics_nodes("Results Pages", nav_r, |_| {
                let i = idx.get();
                idx.set(i + 1);
                Rect {
                    x: x + i as f64 * 46.0,
                    y,
                    width: 40.0,
                    height: 36.0,
                }
            });
            for n in nodes {
                if n.id == ID_PAGINATION {
                    place_semantics_container(tree, n, nav_r);
                } else {
                    let b = n.bounds;
                    let cur = n.selected == Some(true);
                    let lbl = if n.id == ID_PAG_PREV {
                        "‹".into()
                    } else if n.id == ID_PAG_NEXT {
                        "›".into()
                    } else {
                        n.label.replace("Page ", "")
                    };
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .interactive(!n.disabled)
                            .state(part_state(cur, false, n.disabled))
                            .text(lbl)
                            .semantics(n)
                            .style(chip_style(pal, cur)),
                        b,
                    );
                }
            }
            place_label(
                tree,
                NodeId(9902),
                Rect {
                    x,
                    y: y + 54.0,
                    width: 320.0,
                    height: 24.0,
                },
                format!(
                    "Trang hiện tại: {} / {}",
                    s.pagination.current_page(),
                    s.pagination.total_pages()
                ),
                pal.fg_muted,
                13.0,
                false,
            );
        }

        PrimitiveDemo::ProgressMeter => {
            let p_frac = s.progress.fraction().unwrap_or(0.0);
            let m_frac = s.meter.fraction();
            let accent = pal.accent;
            let track = pal.surface_hover;
            let m_col = match s.meter.status() {
                MeterStatus::Optimal => pal.success,
                MeterStatus::Suboptimal => Color::from_rgb8(245, 158, 11),
                MeterStatus::Critical => Color::from_rgb8(239, 68, 68),
            };
            let pr = Rect {
                x,
                y,
                width: 360.0,
                height: 22.0,
            };
            place_part(
                tree,
                PartSpec::new(ID_PROGRESS)
                    .semantics(s.progress.semantics_node("Build Progress", pr))
                    .render_slot(move |cx, rect, _| {
                        cx.fill_rounded_rect(rect, 8.0, track);
                        cx.fill_rounded_rect(
                            Rect {
                                x: rect.x,
                                y: rect.y,
                                width: rect.width * p_frac,
                                height: rect.height,
                            },
                            8.0,
                            accent,
                        );
                    }),
                pr,
            );
            let mr = Rect {
                x,
                y: y + 44.0,
                width: 360.0,
                height: 22.0,
            };
            place_part(
                tree,
                PartSpec::new(ID_METER)
                    .semantics(s.meter.semantics_node("Memory Health", mr))
                    .render_slot(move |cx, rect, _| {
                        cx.fill_rounded_rect(rect, 8.0, track);
                        cx.fill_rounded_rect(
                            Rect {
                                x: rect.x,
                                y: rect.y,
                                width: rect.width * m_frac,
                                height: rect.height,
                            },
                            8.0,
                            m_col,
                        );
                    }),
                mr,
            );
            place_part(
                tree,
                PartSpec::new(ID_PROGRESS_STEP)
                    .interactive(true)
                    .text("+15% Step Progress & Meter")
                    .semantics(SemanticsNode::new(
                        ID_PROGRESS_STEP,
                        Role::Button,
                        "Advance Progress",
                    ))
                    .style(pal.btn_style.clone()),
                Rect {
                    x,
                    y: y + 84.0,
                    width: 220.0,
                    height: 36.0,
                },
            );
        }

        PrimitiveDemo::ToastQueue => {
            place_part(
                tree,
                PartSpec::new(ID_TOAST_ADD)
                    .interactive(true)
                    .text("+ Push Live Toast (3s)")
                    .semantics(SemanticsNode::new(ID_TOAST_ADD, Role::Button, "Push Toast"))
                    .style(pal.btn_style.clone()),
                Rect {
                    x,
                    y,
                    width: 200.0,
                    height: 38.0,
                },
            );
            let idx = std::cell::Cell::new(0usize);
            let nodes = s.toasts.semantics_nodes(|_| {
                let i = idx.get();
                idx.set(i + 1);
                Rect {
                    x,
                    y: y + 54.0 + i as f64 * 42.0,
                    width: 340.0,
                    height: 36.0,
                }
            });
            for n in nodes {
                let b = n.bounds;
                let lbl = n.label.clone();
                place_part(
                    tree,
                    PartSpec::new(n.id)
                        .z_index(20)
                        .text(lbl)
                        .semantics(n)
                        .style(pal.dialog_style.clone()),
                    b,
                );
            }
        }

        PrimitiveDemo::AnimationLab => {
            place_part(
                tree,
                PartSpec::new(ID_ANIM_TRIGGER)
                    .interactive(true)
                    .text("Step CubicBezier Tween")
                    .semantics(SemanticsNode::new(
                        ID_ANIM_TRIGGER,
                        Role::Button,
                        "Step Tween",
                    ))
                    .style(pal.btn_style.clone()),
                Rect {
                    x,
                    y,
                    width: 200.0,
                    height: 36.0,
                },
            );
            place_part(
                tree,
                PartSpec::new(ID_ANIM_SPRING_TOGGLE)
                    .interactive(true)
                    .text(if s.spring_open {
                        "Spring Target: 0.0"
                    } else {
                        "Spring Target: 1.0"
                    })
                    .semantics(SemanticsNode::new(
                        ID_ANIM_SPRING_TOGGLE,
                        Role::Button,
                        "Toggle Spring",
                    ))
                    .style(chip_style(pal, s.spring_open)),
                Rect {
                    x: x + 214.0,
                    y,
                    width: 190.0,
                    height: 36.0,
                },
            );
            let tv = f64::from(s.tween.value(s.last_now).clamp(0.0, 1.0));
            let sv = f64::from(s.spring.value().clamp(0.0, 1.0));
            let accent = pal.accent;
            let suc = pal.success;
            let track = pal.surface_hover;
            place_part(
                tree,
                PartSpec::new(NodeId(9910)).render_slot(move |cx, rect, _| {
                    cx.fill_rounded_rect(
                        Rect {
                            x: rect.x,
                            y: rect.y + 10.0,
                            width: rect.width,
                            height: 10.0,
                        },
                        5.0,
                        track,
                    );
                    cx.fill_rounded_rect(
                        Rect {
                            x: rect.x + (rect.width - 28.0) * tv,
                            y: rect.y + 1.0,
                            width: 28.0,
                            height: 28.0,
                        },
                        14.0,
                        accent,
                    );
                    cx.fill_rounded_rect(
                        Rect {
                            x: rect.x,
                            y: rect.y + 56.0,
                            width: rect.width,
                            height: 10.0,
                        },
                        5.0,
                        track,
                    );
                    cx.fill_rounded_rect(
                        Rect {
                            x: rect.x + (rect.width - 28.0) * sv,
                            y: rect.y + 47.0,
                            width: 28.0,
                            height: 28.0,
                        },
                        14.0,
                        suc,
                    );
                }),
                Rect {
                    x,
                    y: y + 58.0,
                    width: 420.0,
                    height: 90.0,
                },
            );
        }

        PrimitiveDemo::AgentGuardrails => {
            place_part(
                tree,
                PartSpec::new(ID_GUARD_SECRET)
                    .interactive(true)
                    .text_input(true)
                    .text(format!("Secret: {}", s.guard_secret.display_text()))
                    .semantics(
                        s.guard_secret
                            .semantics_node("Secret API Key", Rect::default()),
                    )
                    .style(pal.input_style.clone()),
                Rect {
                    x,
                    y,
                    width: 320.0,
                    height: 38.0,
                },
            );
            place_part(
                tree,
                PartSpec::new(ID_GUARD_CONFIRM)
                    .interactive(true)
                    .text(format!(
                        "Delete Prod DB (confirm guardrail · {})",
                        s.guard_confirm_clicks
                    ))
                    .semantics(
                        SemanticsNode::new(ID_GUARD_CONFIRM, Role::Button, "Delete Prod DB")
                            .with_confirm("Xác nhận xóa cơ sở dữ liệu sản phẩm?"),
                    )
                    .style(pal.btn_style.clone()),
                Rect {
                    x,
                    y: y + 52.0,
                    width: 320.0,
                    height: 38.0,
                },
            );
            place_part(
                tree,
                PartSpec::new(ID_GUARD_OFFLIMITS)
                    .interactive(true)
                    .text("Off-Limits Admin Panel (Ẩn khỏi AI Agent)")
                    .semantics(
                        SemanticsNode::new(ID_GUARD_OFFLIMITS, Role::Button, "Internal Admin")
                            .with_off_limits(),
                    )
                    .style(chip_style(pal, false)),
                Rect {
                    x,
                    y: y + 104.0,
                    width: 320.0,
                    height: 38.0,
                },
            );
        }
        PrimitiveDemo::EngineLab => {
            let fg = pal.fg;
            let accent = pal.accent;
            let border = pal.border;
            let stage_w = (r.width - 40.0).max(420.0);
            place_part(
                tree,
                PartSpec::new(NodeId(9_900))
                    .z_index(1)
                    .semantics(SemanticsNode::new(
                        NodeId(9_900),
                        Role::Region,
                        "Wave 9 Desktop Engine Showcase",
                    ))
                    .render_slot(move |cx, r, _| {
                        // 1. Custom WGSL Shader aurora card (with clean CPU fallback)
                        let shader_rect = Rect {
                            x: r.x,
                            y: r.y,
                            width: (r.width * 0.48).max(180.0),
                            height: 150.0,
                        };
                        const AURORA_WGSL: &str = r#"
fn custom_fragment(in: CustomIn) -> vec4<f32> {
    let c1 = vec3<f32>(0.14, 0.39, 0.92);
    let c2 = vec3<f32>(0.55, 0.24, 0.96);
    let c3 = vec3<f32>(0.06, 0.72, 0.51);
    let mix1 = mix(c1, c2, clamp(in.uv.x, 0.0, 1.0));
    let final_rgb = mix(mix1, c3, clamp(in.uv.y * 0.85, 0.0, 1.0));
    return vec4<f32>(final_rgb, 1.0);
}
"#;
                        cx.draw_custom_shader(
                            shader_rect,
                            14.0,
                            AURORA_WGSL,
                            vec![[1.0, 0.5, 0.25, 1.0]],
                            Color::from_rgb8(59, 130, 246),
                        );

                        // 2. BackdropBlur Glassmorphism panel floating over the shader
                        let glass_rect = Rect {
                            x: shader_rect.x + 18.0,
                            y: shader_rect.y + 42.0,
                            width: (shader_rect.width - 36.0).max(120.0),
                            height: 82.0,
                        };
                        cx.backdrop_blur(
                            glass_rect,
                            12.0,
                            14.0,
                            Color::from_rgba8(255, 255, 255, 42),
                        );
                        cx.stroke_rounded_rect(
                            glass_rect,
                            12.0,
                            1.0,
                            Color::from_rgba8(255, 255, 255, 120),
                        );
                        cx.draw_text_left(
                            Rect {
                                x: glass_rect.x + 14.0,
                                y: glass_rect.y + 18.0,
                                width: glass_rect.width - 28.0,
                                height: 22.0,
                            },
                            "Glassmorphism BackdropBlur + WGSL",
                            uicraft_runtime::TextStyle::new(13.0, (255, 255, 255)).bold(true),
                        );

                        // 3. VectorPath Bézier + 0-dep SvgIcon card
                        let vec_rect = Rect {
                            x: shader_rect.x + shader_rect.width + 16.0,
                            y: r.y,
                            width: (r.width - shader_rect.width - 16.0).max(180.0),
                            height: 150.0,
                        };
                        cx.stroke_rounded_rect(vec_rect, 14.0, 1.0, border);
                        let mut pb = uicraft_runtime::VectorPath::builder();
                        pb.move_to(vec_rect.x as f32 + 16.0, vec_rect.y as f32 + 105.0)
                            .cubic_to(
                                vec_rect.x as f32 + 65.0,
                                vec_rect.y as f32 + 25.0,
                                vec_rect.x as f32 + 125.0,
                                vec_rect.y as f32 + 135.0,
                                vec_rect.x as f32 + vec_rect.width as f32 - 16.0,
                                vec_rect.y as f32 + 60.0,
                            );
                        let wave = pb.build();
                        cx.stroke_path(
                            wave,
                            uicraft_runtime::StrokeStyle::new(3.0)
                                .with_cap(uicraft_runtime::LineCap::Round),
                            accent,
                        );
                        if let Ok(icon) = uicraft_runtime::SvgIcon::parse(
                            r#"<svg viewBox="0 0 24 24"><path d="M12 2L15 9L22 12L15 15L12 22L9 15L2 12L9 9Z" fill="currentColor"/></svg>"#,
                        ) {
                            cx.draw_svg(
                                Rect {
                                    x: vec_rect.x + 16.0,
                                    y: vec_rect.y + 16.0,
                                    width: 24.0,
                                    height: 24.0,
                                },
                                icon,
                                accent,
                            );
                        }
                        cx.draw_text_left(
                            Rect {
                                x: vec_rect.x + 48.0,
                                y: vec_rect.y + 18.0,
                                width: vec_rect.width - 60.0,
                                height: 22.0,
                            },
                            "2D VectorPath + 0-dep SvgIcon",
                            uicraft_runtime::TextStyle::new(13.0, (fg.r, fg.g, fg.b)).bold(true),
                        );
                    }),
                Rect {
                    x,
                    y,
                    width: stage_w,
                    height: 170.0,
                },
            );
        }
        _ => {}
    }
}

pub fn handle_event(
    s: &mut DemoStage,
    demo: PrimitiveDemo,
    event: &InputEvent,
    now: Timestamp,
) -> Vec<Effect> {
    match demo {
        PrimitiveDemo::Calendar => s.calendar.handle_event(event),
        PrimitiveDemo::DatePicker => s.date_picker.handle_event(event),
        PrimitiveDemo::DateRangePicker => s.date_range.handle_event(event),
        PrimitiveDemo::DataGrid => s.data_grid.handle_event(event, 210.0),
        PrimitiveDemo::SortableList => s.sortable.handle_event(event, None),
        PrimitiveDemo::KanbanBoard => {
            if let InputEvent::PointerDown {
                button: PointerButton::Primary,
                target: Some(ID_KANBAN_MOVE_BTN),
                ..
            } = event
                && let Some(card) = s
                    .kanban
                    .columns()
                    .first()
                    .and_then(|c| c.cards.first())
                    .map(|c| c.id)
            {
                let mut e = s.kanban.pointer_down(
                    PointerButton::Primary,
                    card,
                    uicraft_behaviors::Point { x: 0.0, y: 0.0 },
                );
                e.extend(s.kanban.pointer_move(
                    uicraft_behaviors::Point { x: 100.0, y: 0.0 },
                    Some(DropTarget {
                        container: ContainerId(3),
                        position: DropPosition::Append,
                    }),
                ));
                let (_, up) = s.kanban.pointer_up(PointerButton::Primary);
                e.extend(up);
                return e;
            }
            if let InputEvent::KeyDown { key, .. } = event {
                let (_, e) = s.kanban.handle_key_down(key);
                return e;
            }
            Vec::new()
        }
        PrimitiveDemo::FileDropZone => {
            if let InputEvent::PointerDown {
                button: PointerButton::Primary,
                target: Some(ID_DROP_SIM_GOOD),
                ..
            } = event
            {
                return s.drop_zone.drop_files(vec![DroppedFile::new(
                    "custom_theme.toml",
                    "text/plain",
                    4_200,
                )]);
            }
            if let InputEvent::PointerDown {
                button: PointerButton::Primary,
                target: Some(ID_DROP_SIM_BAD),
                ..
            } = event
            {
                return s.drop_zone.drop_files(vec![DroppedFile::new(
                    "virus.exe",
                    "application/octet-stream",
                    9_000,
                )]);
            }
            s.drop_zone.handle_event(event)
        }
        PrimitiveDemo::ScrollArea => s.scroll_area.handle_event(event, 210.0),
        PrimitiveDemo::Tree => s.tree.handle_event(event, now),
        PrimitiveDemo::Pagination => s.pagination.handle_event(event),
        PrimitiveDemo::ProgressMeter => {
            if let InputEvent::PointerDown {
                button: PointerButton::Primary,
                target: Some(ID_PROGRESS_STEP),
                ..
            } = event
            {
                let next_p = ((s.progress.value().unwrap_or(0.0) + 15.0) % 105.0).min(100.0);
                let next_m = ((s.meter.value() + 18.0) % 105.0).min(100.0);
                let mut e = s.progress.set_value(Some(next_p));
                e.extend(s.meter.set_value(next_m));
                return e;
            }
            Vec::new()
        }
        PrimitiveDemo::ToastQueue => {
            if let InputEvent::PointerDown {
                button: PointerButton::Primary,
                target: Some(ID_TOAST_ADD),
                ..
            } = event
            {
                let id = NodeId(s.next_toast_id);
                let tid = TimerId(s.next_toast_id);
                s.next_toast_id += 1;
                return s.toasts.push(
                    id,
                    tid,
                    format!("Thông báo #{} đã lưu!", id.0 - 9041),
                    3000,
                    now,
                );
            }
            s.toasts.handle_event(event)
        }
        PrimitiveDemo::AnimationLab => {
            if let InputEvent::PointerDown {
                button: PointerButton::Primary,
                target: Some(ID_ANIM_TRIGGER),
                ..
            } = event
            {
                let target = if s.tween.value(now) > 0.5 { 0.0 } else { 1.0 };
                s.tween.retarget(target, now, 600);
                return vec![
                    Effect::ScheduleTimer {
                        id: TIMER_ANIM,
                        delay_ms: 16,
                    },
                    Effect::RequestRedraw,
                ];
            }
            if let InputEvent::PointerDown {
                button: PointerButton::Primary,
                target: Some(ID_ANIM_SPRING_TOGGLE),
                ..
            } = event
            {
                s.spring_open = !s.spring_open;
                s.spring
                    .set_target(if s.spring_open { 1.0 } else { 0.0 }, now);
                let _ = s.spring.step_to(Timestamp(now.0 + 32));
                return vec![
                    Effect::ScheduleTimer {
                        id: TIMER_ANIM,
                        delay_ms: 16,
                    },
                    Effect::RequestRedraw,
                ];
            }
            if let InputEvent::TimerFired(TIMER_ANIM) = event {
                let active = s.spring.step_to(now);
                let mut e = vec![Effect::RequestRedraw];
                if active || !s.tween.is_finished(now) {
                    e.push(Effect::ScheduleTimer {
                        id: TIMER_ANIM,
                        delay_ms: 16,
                    });
                }
                return e;
            }
            Vec::new()
        }
        PrimitiveDemo::AgentGuardrails => {
            if let InputEvent::PointerDown {
                button: PointerButton::Primary,
                target: Some(ID_GUARD_CONFIRM),
                ..
            }
            | InputEvent::SemanticAction {
                target: ID_GUARD_CONFIRM,
                action: uicraft_behaviors::SemanticAction::Click,
            } = event
            {
                s.guard_confirm_clicks += 1;
                return vec![Effect::Activated(ID_GUARD_CONFIRM), Effect::RequestRedraw];
            }
            if let InputEvent::KeyDown {
                key: Key::Enter, ..
            } = event
            {
                return Vec::new();
            }
            s.guard_secret.handle_event(event, now)
        }
        _ => Vec::new(),
    }
}
