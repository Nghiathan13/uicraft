//! Nhóm 1 (Focus & Press — 8 tabs) & Nhóm 2 (Selection & Typeahead — 5 tabs).

use uicraft_behaviors::{
    CheckedState, Effect, InputEvent, NodeId, PointerButton, Rect, Role, SemanticsNode, Timestamp,
};
use uicraft_runtime::{PartSpec, PartState, PartStateFlags, UnstyledTree};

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
        PrimitiveDemo::Buttons => {
            place_part(
                tree,
                PartSpec::new(ID_BTN_PRIMARY)
                    .interactive(true)
                    .state(
                        PartState::new().with_flag(PartStateFlags::PRESSED, s.button.is_pressed()),
                    )
                    .text(format!("Primary Button ({})", s.button_clicks))
                    .semantics(s.button.semantics_node("Primary Action", Rect::default()))
                    .style(pal.btn_style.clone()),
                Rect {
                    x,
                    y,
                    width: 200.0,
                    height: 40.0,
                },
            );
            place_part(
                tree,
                PartSpec::new(ID_TOGGLE_BTN)
                    .interactive(true)
                    .state(part_state(false, s.toggle_btn.is_toggled(), false))
                    .text(if s.toggle_btn.is_toggled() {
                        "ToggleButton: ON"
                    } else {
                        "ToggleButton: OFF"
                    })
                    .semantics(s.toggle_btn.semantics_node("Pin Panel", Rect::default()))
                    .style(pal.switch_style.clone()),
                Rect {
                    x: x + 216.0,
                    y,
                    width: 180.0,
                    height: 40.0,
                },
            );

            let tg_bounds = Rect {
                x,
                y: y + 64.0,
                width: 320.0,
                height: 38.0,
            };
            let nodes = s
                .toggle_group
                .semantics_nodes("Text Format", tg_bounds, |id| {
                    let idx = (id.0 - 1011) as f64;
                    Rect {
                        x: x + idx * 106.0,
                        y: y + 64.0,
                        width: 98.0,
                        height: 38.0,
                    }
                });
            for node in nodes {
                if node.id == ID_TOGGLE_GRP {
                    place_semantics_container(tree, node, tg_bounds);
                } else {
                    let b = node.bounds;
                    let on = s.toggle_group.selected_ids().contains(&node.id);
                    let lbl = node.label.clone();
                    place_part(
                        tree,
                        PartSpec::new(node.id)
                            .interactive(true)
                            .state(part_state(on, on, node.disabled))
                            .text(lbl)
                            .semantics(node)
                            .style(chip_style(pal, on)),
                        b,
                    );
                }
            }
            place_label(
                tree,
                NodeId(1900),
                Rect {
                    x,
                    y: y + 120.0,
                    width: 460.0,
                    height: 24.0,
                },
                format!(
                    "ToggleGroup đang chọn: {} mục",
                    s.toggle_group.selected_ids().len()
                ),
                pal.fg_muted,
                13.0,
                false,
            );
        }

        PrimitiveDemo::Toolbar => {
            let labels = [
                (NodeId(1021), "Cut"),
                (NodeId(1022), "Copy"),
                (NodeId(1023), "Paste"),
                (NodeId(1024), "Format"),
            ];
            let bar_r = Rect {
                x,
                y,
                width: 420.0,
                height: 40.0,
            };
            let sem_items: Vec<(NodeId, std::borrow::Cow<'static, str>, bool)> = labels
                .iter()
                .map(|&(id, l)| (id, l.into(), false))
                .collect();
            let nodes = s
                .toolbar
                .semantics_nodes(ID_TB, "Editor Toolbar", &sem_items, |id| {
                    let i = (id.0.saturating_sub(1021)) as f64;
                    Rect {
                        x: x + i * 102.0,
                        y,
                        width: 94.0,
                        height: 38.0,
                    }
                });
            for n in nodes {
                if n.id == ID_TB {
                    place_semantics_container(tree, n, bar_r);
                } else {
                    let b = n.bounds;
                    let active = s.toolbar.focused() == Some(n.id);
                    let lbl = n.label.clone();
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .interactive(true)
                            .state(part_state(active, false, false))
                            .text(lbl)
                            .semantics(n)
                            .style(chip_style(pal, active)),
                        b,
                    );
                }
            }
            place_label(
                tree,
                NodeId(1901),
                Rect {
                    x,
                    y: y + 60.0,
                    width: 420.0,
                    height: 26.0,
                },
                format!("Lệnh vừa kích hoạt: {}", s.toolbar_last),
                pal.fg_muted,
                13.0,
                false,
            );
        }

        PrimitiveDemo::Tabs => {
            let items = [
                (NodeId(1031), "Overview"),
                (NodeId(1032), "Behaviors"),
                (NodeId(1033), "Semantics"),
            ];
            let bar_r = Rect {
                x,
                y,
                width: 380.0,
                height: 38.0,
            };
            let sem_items: Vec<(NodeId, std::borrow::Cow<'static, str>, bool)> =
                items.iter().map(|&(id, l)| (id, l.into(), false)).collect();
            let nodes = s
                .tabs
                .semantics_nodes(ID_TABS, "Section Tabs", &sem_items, |id| {
                    let i = (id.0.saturating_sub(1031)) as f64;
                    Rect {
                        x: x + i * 124.0,
                        y,
                        width: 116.0,
                        height: 36.0,
                    }
                });
            for n in nodes {
                if n.id == ID_TABS {
                    place_semantics_container(tree, n, bar_r);
                } else {
                    let b = n.bounds;
                    let sel = s.tabs.selected() == Some(n.id);
                    let lbl = n.label.clone();
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .interactive(true)
                            .state(part_state(sel, false, false))
                            .text(lbl)
                            .semantics(n)
                            .style(chip_style(pal, sel)),
                        b,
                    );
                }
            }
            let body = match s.tabs.selected() {
                Some(NodeId(1032)) => "Tabs dùng RovingFocus + SelectionModel (Automatic/Manual).",
                Some(NodeId(1033)) => "Tự động xuất Role::TabList + Role::Tab kèm aria-selected!",
                _ => "Bấm mũi tên ←/→/Home/End để chuyển Tab mượt mà.",
            };
            place_label(
                tree,
                NodeId(1902),
                Rect {
                    x,
                    y: y + 58.0,
                    width: 480.0,
                    height: 36.0,
                },
                body.to_string(),
                pal.fg,
                14.0,
                false,
            );
        }

        PrimitiveDemo::RadioGroup => {
            let items = [
                (NodeId(1041), "GPU Backend (wgpu 30)", false),
                (NodeId(1042), "CPU Fallback (tiny-skia)", false),
                (NodeId(1043), "Legacy OpenGL (Disabled)", true),
            ];
            let sem_items: Vec<(NodeId, std::borrow::Cow<'static, str>, bool)> =
                items.iter().map(|&(id, l, d)| (id, l.into(), d)).collect();
            let grp_r = Rect {
                x,
                y,
                width: 320.0,
                height: 132.0,
            };
            let nodes = s
                .radio_group
                .semantics_nodes(ID_RG, "Renderer Mode", &sem_items, |id| {
                    let i = (id.0.saturating_sub(1041)) as f64;
                    Rect {
                        x,
                        y: y + i * 44.0,
                        width: 300.0,
                        height: 36.0,
                    }
                });
            for n in nodes {
                if n.id == ID_RG {
                    place_semantics_container(tree, n, grp_r);
                } else {
                    let b = n.bounds;
                    let sel = s.radio_group.selected() == Some(n.id);
                    let mark = if sel { "(●) " } else { "( ) " };
                    let lbl = format!("{mark}{}", n.label);
                    let dis = n.disabled;
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .interactive(!dis)
                            .state(part_state(sel, sel, dis))
                            .text(lbl)
                            .semantics(n)
                            .style(chip_style(pal, sel)),
                        b,
                    );
                }
            }
        }

        PrimitiveDemo::CheckboxSwitch => {
            let cb_txt = match s.checkbox.state() {
                CheckedState::Checked => "[✓] Checkbox: Checked",
                CheckedState::Indeterminate => "[-] Checkbox: Indeterminate",
                CheckedState::Unchecked => "[ ] Checkbox: Unchecked",
            };
            place_part(
                tree,
                PartSpec::new(ID_CHECKBOX)
                    .interactive(true)
                    .state(part_state(false, s.checkbox.is_checked(), false))
                    .text(cb_txt)
                    .semantics(s.checkbox.semantics_node("Accept License", Rect::default()))
                    .style(chip_style(pal, s.checkbox.is_checked())),
                Rect {
                    x,
                    y,
                    width: 250.0,
                    height: 40.0,
                },
            );
            place_part(
                tree,
                PartSpec::new(ID_SWITCH)
                    .interactive(true)
                    .state(part_state(false, s.switch.is_on(), false))
                    .text(if s.switch.is_on() {
                        "Switch: ON"
                    } else {
                        "Switch: OFF"
                    })
                    .semantics(s.switch.semantics_node("Enable Telemetry", Rect::default()))
                    .style(pal.switch_style.clone()),
                Rect {
                    x,
                    y: y + 56.0,
                    width: 200.0,
                    height: 38.0,
                },
            );
        }

        PrimitiveDemo::Breadcrumb => {
            let nav_r = Rect {
                x,
                y,
                width: 460.0,
                height: 36.0,
            };
            let nodes = s.breadcrumb.semantics_nodes("Path", nav_r, |id| {
                let i = (id.0.saturating_sub(1061)) as f64;
                Rect {
                    x: x + i * 145.0,
                    y,
                    width: 135.0,
                    height: 34.0,
                }
            });
            for n in nodes {
                if n.id == ID_BREADCRUMB {
                    place_semantics_container(tree, n, nav_r);
                } else {
                    let b = n.bounds;
                    let cur = n.label.as_ref() == s.breadcrumb_current;
                    let lbl = n.label.clone();
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .interactive(true)
                            .state(part_state(cur, false, false))
                            .text(lbl)
                            .semantics(n)
                            .style(chip_style(pal, cur)),
                        b,
                    );
                }
            }
            place_label(
                tree,
                NodeId(1903),
                Rect {
                    x,
                    y: y + 52.0,
                    width: 420.0,
                    height: 24.0,
                },
                format!("Vị trí hiện tại: /{}", s.breadcrumb_current),
                pal.fg_muted,
                13.0,
                false,
            );
        }

        PrimitiveDemo::Stepper => {
            let nav_r = Rect {
                x,
                y,
                width: 520.0,
                height: 40.0,
            };
            let rects = [
                Rect {
                    x,
                    y,
                    width: 165.0,
                    height: 38.0,
                },
                Rect {
                    x: x + 175.0,
                    y,
                    width: 165.0,
                    height: 38.0,
                },
                Rect {
                    x: x + 350.0,
                    y,
                    width: 165.0,
                    height: 38.0,
                },
            ];
            let nodes = s.stepper.semantics_nodes("Setup Flow", nav_r, &rects);
            for n in nodes {
                if n.id == ID_STEPPER {
                    place_semantics_container(tree, n, nav_r);
                } else {
                    let b = n.bounds;
                    let sel = n.selected == Some(true);
                    let lbl = format!("{} [{}]", n.label, n.value_text.as_deref().unwrap_or(""));
                    let dis = n.disabled;
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .interactive(!dis)
                            .state(part_state(sel, false, dis))
                            .text(lbl)
                            .semantics(n)
                            .style(chip_style(pal, sel)),
                        b,
                    );
                }
            }
            place_part(
                tree,
                PartSpec::new(ID_STEP_PREV)
                    .interactive(true)
                    .text("← Prev Step")
                    .semantics(SemanticsNode::new(
                        ID_STEP_PREV,
                        Role::Button,
                        "Previous Step",
                    ))
                    .style(chip_style(pal, false)),
                Rect {
                    x,
                    y: y + 60.0,
                    width: 130.0,
                    height: 36.0,
                },
            );
            place_part(
                tree,
                PartSpec::new(ID_STEP_NEXT)
                    .interactive(true)
                    .text("Complete & Next →")
                    .semantics(SemanticsNode::new(
                        ID_STEP_NEXT,
                        Role::Button,
                        "Complete and Next",
                    ))
                    .style(pal.btn_style.clone()),
                Rect {
                    x: x + 144.0,
                    y: y + 60.0,
                    width: 170.0,
                    height: 36.0,
                },
            );
        }

        PrimitiveDemo::Carousel => {
            let reg_r = Rect {
                x,
                y,
                width: 460.0,
                height: 150.0,
            };
            let prev_r = Rect {
                x,
                y: y + 96.0,
                width: 96.0,
                height: 36.0,
            };
            let next_r = Rect {
                x: x + 364.0,
                y: y + 96.0,
                width: 96.0,
                height: 36.0,
            };
            let dot_rs = [
                Rect {
                    x: x + 150.0,
                    y: y + 100.0,
                    width: 48.0,
                    height: 28.0,
                },
                Rect {
                    x: x + 206.0,
                    y: y + 100.0,
                    width: 48.0,
                    height: 28.0,
                },
                Rect {
                    x: x + 262.0,
                    y: y + 100.0,
                    width: 48.0,
                    height: 28.0,
                },
            ];
            let slides = [
                "Slide 1: 0-Dependency Sans-I/O Behaviors (27 modules)",
                "Slide 2: 51 Unstyled Headless Primitives (100% Auto-Semantics)",
                "Slide 3: Dual GPU wgpu 30 + CPU tiny-skia (100% Exact Pixel Damage)",
            ];
            place_part(
                tree,
                PartSpec::new(NodeId(1904))
                    .text(slides[s.carousel.active_index()])
                    .style(pal.card_style.clone()),
                Rect {
                    x,
                    y,
                    width: 460.0,
                    height: 82.0,
                },
            );
            let nodes =
                s.carousel
                    .semantics_nodes("Feature Carousel", reg_r, prev_r, next_r, &dot_rs);
            for n in nodes {
                if matches!(n.role, Role::Region | Role::TabList | Role::Status) {
                    place_semantics_container(tree, n, reg_r);
                } else {
                    let b = n.bounds;
                    let sel = n.selected == Some(true);
                    let lbl = match n.id {
                        NodeId(1081) => "← Prev".into(),
                        NodeId(1082) => "Next →".into(),
                        _ => format!("{}", n.id.0 - 1084),
                    };
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .interactive(true)
                            .state(part_state(sel, false, n.disabled))
                            .text(lbl)
                            .semantics(n)
                            .style(chip_style(pal, sel)),
                        b,
                    );
                }
            }
        }

        PrimitiveDemo::Listbox => {
            let list_r = Rect {
                x,
                y,
                width: 320.0,
                height: 170.0,
            };
            let nodes = s
                .listbox
                .semantics_nodes(ID_LISTBOX, "Tech Stack", true, |id| {
                    let i = (id.0.saturating_sub(2001)) as f64;
                    Rect {
                        x,
                        y: y + i * 40.0,
                        width: 320.0,
                        height: 34.0,
                    }
                });
            for n in nodes {
                if n.id == ID_LISTBOX {
                    place_semantics_container(tree, n, list_r);
                } else {
                    let b = n.bounds;
                    let sel = s.listbox.is_selected(n.id);
                    let lbl = format!("{} {}", if sel { "✓" } else { "○" }, n.label);
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .interactive(true)
                            .state(part_state(sel, false, n.disabled))
                            .text(lbl)
                            .semantics(n)
                            .style(chip_style(pal, sel)),
                        b,
                    );
                }
            }
        }

        PrimitiveDemo::Select => {
            let trig_r = Rect {
                x,
                y,
                width: 300.0,
                height: 38.0,
            };
            let pop_r = Rect {
                x,
                y: y + 44.0,
                width: 300.0,
                height: 118.0,
            };
            let nodes = s.select.semantics_nodes("Backend", trig_r, pop_r, |id| {
                let i = (id.0.saturating_sub(2012)) as f64;
                Rect {
                    x,
                    y: y + 46.0 + i * 36.0,
                    width: 300.0,
                    height: 32.0,
                }
            });
            for n in nodes {
                if n.id == ID_SELECT_TRIG {
                    let lbl = format!(
                        "{} {}",
                        n.value_text.as_deref().unwrap_or("Chọn..."),
                        if s.select.is_open() { "▲" } else { "▼" }
                    );
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .interactive(true)
                            .state(
                                PartState::new()
                                    .with_flag(PartStateFlags::OPEN, s.select.is_open()),
                            )
                            .text(lbl)
                            .semantics(n)
                            .style(pal.input_style.clone()),
                        trig_r,
                    );
                } else if n.id == ID_SELECT_POP {
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .z_index(20)
                            .semantics(n)
                            .style(pal.dialog_style.clone()),
                        pop_r,
                    );
                } else {
                    let b = n.bounds;
                    let sel = n.selected == Some(true);
                    let lbl = n.label.clone();
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .z_index(21)
                            .interactive(true)
                            .state(part_state(sel, false, false))
                            .text(lbl)
                            .semantics(n)
                            .style(chip_style(pal, sel)),
                        b,
                    );
                }
            }
        }

        PrimitiveDemo::Combobox => {
            let in_r = Rect {
                x,
                y,
                width: 320.0,
                height: 38.0,
            };
            let pop_r = Rect {
                x,
                y: y + 44.0,
                width: 320.0,
                height: 150.0,
            };
            let idx = std::cell::Cell::new(0usize);
            let nodes = s
                .combobox
                .semantics_nodes("Filter Behaviors", in_r, pop_r, |_| {
                    let i = idx.get();
                    idx.set(i + 1);
                    Rect {
                        x,
                        y: y + 48.0 + i as f64 * 34.0,
                        width: 320.0,
                        height: 30.0,
                    }
                });
            for n in nodes {
                if n.id == ID_COMBO_INPUT {
                    let chips = s.combobox.selected_ids().len();
                    let txt = if s.combobox.query().is_empty() {
                        format!("Gõ lọc... (đã chọn {chips} chip)")
                    } else {
                        s.combobox.query().to_string()
                    };
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .interactive(true)
                            .text_input(true)
                            .text(txt)
                            .semantics(n)
                            .style(pal.input_style.clone()),
                        in_r,
                    );
                } else if n.id == ID_COMBO_LIST {
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .z_index(20)
                            .semantics(n)
                            .style(pal.dialog_style.clone()),
                        pop_r,
                    );
                } else {
                    let b = n.bounds;
                    let sel = s.combobox.selected_ids().contains(&n.id);
                    let lbl = format!("{} {}", if sel { "✓" } else { "+" }, n.label);
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .z_index(21)
                            .interactive(true)
                            .state(part_state(sel, false, false))
                            .text(lbl)
                            .semantics(n)
                            .style(chip_style(pal, sel)),
                        b,
                    );
                }
            }
        }

        PrimitiveDemo::Dropdown => {
            let trig_r = Rect {
                x,
                y,
                width: 210.0,
                height: 38.0,
            };
            let menu_r = Rect {
                x,
                y: y + 44.0,
                width: 240.0,
                height: 116.0,
            };
            let nodes = s.dropdown.semantics_nodes("Actions Menu", |id| {
                if id == ID_DROPDOWN_TRIG {
                    trig_r
                } else if id == ID_DROPDOWN_MENU {
                    menu_r
                } else {
                    let i = (id.0.saturating_sub(2032)) as f64;
                    Rect {
                        x: x + 4.0,
                        y: y + 48.0 + i * 34.0,
                        width: 232.0,
                        height: 30.0,
                    }
                }
            });
            for n in nodes {
                if n.id == ID_DROPDOWN_TRIG {
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .interactive(true)
                            .text("Actions Menu ▼")
                            .semantics(n)
                            .style(pal.btn_style.clone()),
                        trig_r,
                    );
                } else if n.id == ID_DROPDOWN_MENU {
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .z_index(20)
                            .semantics(n)
                            .style(pal.dialog_style.clone()),
                        menu_r,
                    );
                } else {
                    let b = n.bounds;
                    let lbl = n.label.clone();
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .z_index(21)
                            .interactive(true)
                            .text(lbl)
                            .semantics(n)
                            .style(chip_style(pal, false)),
                        b,
                    );
                }
            }
            place_label(
                tree,
                NodeId(2901),
                Rect {
                    x: x + 230.0,
                    y: y + 8.0,
                    width: 260.0,
                    height: 24.0,
                },
                format!("Vừa chọn: {}", s.dropdown_last),
                pal.fg_muted,
                13.0,
                false,
            );
        }

        PrimitiveDemo::CommandPalette => {
            place_part(
                tree,
                PartSpec::new(ID_CMD_OPEN_BTN)
                    .interactive(true)
                    .text("Open Command Palette (Ctrl+K)")
                    .semantics(SemanticsNode::new(
                        ID_CMD_OPEN_BTN,
                        Role::Button,
                        "Open Command Palette",
                    ))
                    .style(pal.btn_style.clone()),
                Rect {
                    x,
                    y,
                    width: 260.0,
                    height: 40.0,
                },
            );
            place_label(
                tree,
                NodeId(2902),
                Rect {
                    x,
                    y: y + 54.0,
                    width: 420.0,
                    height: 24.0,
                },
                format!("Trạng thái: {}", s.command_last),
                pal.fg_muted,
                13.0,
                false,
            );
            if s.command.is_open() {
                let pal_r = Rect {
                    x: x + 40.0,
                    y: y + 20.0,
                    width: 380.0,
                    height: 185.0,
                };
                let nodes = s
                    .command
                    .semantics_nodes(ID_CMD_INPUT, "Command Palette", |id| {
                        if id == ID_CMD_PALETTE {
                            pal_r
                        } else if id == ID_CMD_INPUT {
                            Rect {
                                x: pal_r.x + 12.0,
                                y: pal_r.y + 12.0,
                                width: 356.0,
                                height: 34.0,
                            }
                        } else {
                            let i = (id.0.saturating_sub(2044)) as f64;
                            Rect {
                                x: pal_r.x + 12.0,
                                y: pal_r.y + 56.0 + i * 36.0,
                                width: 356.0,
                                height: 32.0,
                            }
                        }
                    });
                for n in nodes {
                    if n.id == ID_CMD_PALETTE {
                        place_part(
                            tree,
                            PartSpec::new(n.id)
                                .z_index(30)
                                .interactive(true)
                                .semantics(n)
                                .style(pal.dialog_style.clone()),
                            pal_r,
                        );
                    } else if n.id == ID_CMD_INPUT {
                        let b = n.bounds;
                        let q = if s.command.query().is_empty() {
                            "Gõ lệnh (dark / light / aaa)...".to_string()
                        } else {
                            s.command.query().to_string()
                        };
                        place_part(
                            tree,
                            PartSpec::new(n.id)
                                .z_index(31)
                                .interactive(true)
                                .text_input(true)
                                .text(q)
                                .semantics(n)
                                .style(pal.input_style.clone()),
                            b,
                        );
                    } else if matches!(n.role, Role::Listbox) {
                        place_part(tree, PartSpec::new(n.id).z_index(31).semantics(n), pal_r);
                    } else {
                        let b = n.bounds;
                        let lbl = n.label.clone();
                        place_part(
                            tree,
                            PartSpec::new(n.id)
                                .z_index(32)
                                .interactive(true)
                                .text(lbl)
                                .semantics(n)
                                .style(chip_style(pal, false)),
                            b,
                        );
                    }
                }
            }
        }
        _ => {}
    }
}

pub fn handle_event(
    s: &mut DemoStage,
    demo: PrimitiveDemo,
    event: &InputEvent,
    now: Timestamp,
) -> (Vec<Effect>, Option<usize>) {
    let mut theme_switch = None;
    let eff = match demo {
        PrimitiveDemo::Buttons => {
            let mut e = s.button.handle_event(event);
            if e.contains(&Effect::Activated(ID_BTN_PRIMARY)) {
                s.button_clicks += 1;
            }
            e.extend(s.toggle_btn.handle_event(event));
            e.extend(s.toggle_group.handle_event(event));
            e
        }
        PrimitiveDemo::Toolbar => {
            let e = s.toolbar.handle_event(event);
            for ef in &e {
                if let Effect::Activated(id) = *ef {
                    s.toolbar_last = match id {
                        NodeId(1021) => "Cut",
                        NodeId(1022) => "Copy",
                        NodeId(1023) => "Paste",
                        NodeId(1024) => "Format",
                        _ => s.toolbar_last,
                    };
                }
            }
            e
        }
        PrimitiveDemo::Tabs => s.tabs.handle_event(event),
        PrimitiveDemo::RadioGroup => s.radio_group.handle_event(event),
        PrimitiveDemo::CheckboxSwitch => {
            let mut e = s.checkbox.handle_event(event);
            e.extend(s.switch.handle_event(event));
            e
        }
        PrimitiveDemo::Breadcrumb => {
            let e = s.breadcrumb.handle_event(event);
            for ef in &e {
                if let Effect::Activated(id) = *ef {
                    s.breadcrumb_current = match id {
                        NodeId(1061) => "Workspace".into(),
                        NodeId(1062) => "Crates".into(),
                        _ => "uicraft-primitives".into(),
                    };
                }
            }
            e
        }
        PrimitiveDemo::Stepper => {
            if let InputEvent::PointerDown {
                button: PointerButton::Primary,
                target: Some(ID_STEP_PREV),
                ..
            } = event
            {
                return (s.stepper.prev_step(), None);
            }
            if let InputEvent::PointerDown {
                button: PointerButton::Primary,
                target: Some(ID_STEP_NEXT),
                ..
            } = event
            {
                return (s.stepper.next_step(), None);
            }
            s.stepper.handle_event(event)
        }
        PrimitiveDemo::Carousel => s.carousel.handle_event(event),
        PrimitiveDemo::Listbox => s.listbox.handle_event(event, now),
        PrimitiveDemo::Select => s.select.handle_event(event, now),
        PrimitiveDemo::Combobox => s.combobox.handle_event(event),
        PrimitiveDemo::Dropdown => {
            let e = s.dropdown.handle_event(event, now);
            for ef in &e {
                if let Effect::Activated(id) = *ef {
                    s.dropdown_last = match id {
                        NodeId(2032) => "Export JSON Snapshot".into(),
                        NodeId(2033) => "Run WAI-ARIA Audit".into(),
                        NodeId(2034) => "Switch Theme".into(),
                        _ => s.dropdown_last.clone(),
                    };
                }
            }
            e
        }
        PrimitiveDemo::CommandPalette => {
            if let InputEvent::PointerDown {
                button: PointerButton::Primary,
                target: Some(ID_CMD_OPEN_BTN),
                ..
            } = event
            {
                return (s.command.open(Some(ID_CMD_OPEN_BTN)), None);
            }
            let e = s.command.handle_event(event, now, Some(ID_CMD_OPEN_BTN));
            for ef in &e {
                if let Effect::Activated(id) = *ef {
                    match id {
                        NodeId(2044) => {
                            theme_switch = Some(0);
                            s.command_last = "Đã chuyển: Minimal Dark (JSON)".into();
                        }
                        NodeId(2045) => {
                            theme_switch = Some(1);
                            s.command_last = "Đã chuyển: Light Editorial (TOML)".into();
                        }
                        NodeId(2046) => {
                            theme_switch = Some(2);
                            s.command_last = "Đã chuyển: High Contrast AAA".into();
                        }
                        _ => {}
                    }
                }
            }
            e
        }
        _ => Vec::new(),
    };
    (eff, theme_switch)
}
