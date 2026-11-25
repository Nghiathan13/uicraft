//! Nhóm 3 (Overlays & FocusTrap — 5 tabs), Nhóm 4 (Hover & SafePolygon — 4 tabs),
//! Nhóm 5 (Text & Forms — 5 tabs) và Nhóm 6 (Drag, Spin & Color — 6 tabs).

use uicraft_behaviors::{
    Effect, InputEvent, NodeId, PointerButton, Rect, Role, SemanticsNode, Timestamp,
};
use uicraft_primitives::{RustSyntaxHighlighter, SyntaxHighlighter, SyntaxTokenKind};
use uicraft_runtime::{
    Color, FontFamily, PartSpec, SubpixelMode, TextAlign, TextOverflow, TextRun, TextStyle,
    UnstyledTree,
};

use crate::catalog::PrimitiveDemo;
use crate::demos::{chip_style, place_label, place_part, place_semantics_container};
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
        PrimitiveDemo::Dialog => {
            place_part(
                tree,
                PartSpec::new(ID_DLG_OPEN)
                    .interactive(true)
                    .text("Open Modal Dialog")
                    .semantics(SemanticsNode::new(
                        ID_DLG_OPEN,
                        Role::Button,
                        "Open Modal Dialog",
                    ))
                    .style(pal.btn_style.clone()),
                Rect {
                    x,
                    y,
                    width: 200.0,
                    height: 40.0,
                },
            );
            place_label(
                tree,
                NodeId(3901),
                Rect {
                    x,
                    y: y + 54.0,
                    width: 420.0,
                    height: 24.0,
                },
                format!("Trạng thái Dialog: {}", s.dialog_status),
                pal.fg_muted,
                13.0,
                false,
            );
            if s.dialog.is_open() {
                let dlg_r = Rect {
                    x: x + 40.0,
                    y: y + 36.0,
                    width: 340.0,
                    height: 150.0,
                };
                place_part(
                    tree,
                    PartSpec::new(ID_DLG)
                        .z_index(25)
                        .interactive(true)
                        .semantics(
                            s.dialog
                                .semantics_node(
                                    "Confirm Action",
                                    dlg_r,
                                    [ID_DLG_CANCEL, ID_DLG_CONFIRM],
                                )
                                .unwrap(),
                        )
                        .style(pal.dialog_style.clone()),
                    dlg_r,
                );
                place_part(
                    tree,
                    PartSpec::new(ID_DLG_CANCEL)
                        .z_index(26)
                        .interactive(true)
                        .text("Cancel")
                        .semantics(SemanticsNode::new(ID_DLG_CANCEL, Role::Button, "Cancel"))
                        .style(chip_style(pal, false)),
                    Rect {
                        x: dlg_r.x + 20.0,
                        y: dlg_r.y + 92.0,
                        width: 130.0,
                        height: 36.0,
                    },
                );
                place_part(
                    tree,
                    PartSpec::new(ID_DLG_CONFIRM)
                        .z_index(26)
                        .interactive(true)
                        .text("Confirm")
                        .semantics(SemanticsNode::new(ID_DLG_CONFIRM, Role::Button, "Confirm"))
                        .style(pal.btn_style.clone()),
                    Rect {
                        x: dlg_r.x + 190.0,
                        y: dlg_r.y + 92.0,
                        width: 130.0,
                        height: 36.0,
                    },
                );
            }
        }

        PrimitiveDemo::AlertDialog => {
            place_part(
                tree,
                PartSpec::new(ID_ADLG_OPEN)
                    .interactive(true)
                    .text("Open AlertDialog (No Backdrop Dismiss)")
                    .semantics(SemanticsNode::new(
                        ID_ADLG_OPEN,
                        Role::Button,
                        "Open AlertDialog",
                    ))
                    .style(pal.btn_style.clone()),
                Rect {
                    x,
                    y,
                    width: 290.0,
                    height: 40.0,
                },
            );
            place_label(
                tree,
                NodeId(3902),
                Rect {
                    x,
                    y: y + 54.0,
                    width: 420.0,
                    height: 24.0,
                },
                format!("Trạng thái AlertDialog: {}", s.alert_status),
                pal.fg_muted,
                13.0,
                false,
            );
            if s.alert_dialog.is_open() {
                let dlg_r = Rect {
                    x: x + 40.0,
                    y: y + 36.0,
                    width: 340.0,
                    height: 150.0,
                };
                place_part(
                    tree,
                    PartSpec::new(ID_ADLG)
                        .z_index(25)
                        .interactive(true)
                        .semantics(
                            s.alert_dialog
                                .semantics_node(
                                    "Destructive Alert",
                                    dlg_r,
                                    [ID_ADLG_CANCEL, ID_ADLG_CONFIRM],
                                )
                                .unwrap(),
                        )
                        .style(pal.dialog_style.clone()),
                    dlg_r,
                );
                place_part(
                    tree,
                    PartSpec::new(ID_ADLG_CANCEL)
                        .z_index(26)
                        .interactive(true)
                        .text("Keep Data")
                        .semantics(SemanticsNode::new(
                            ID_ADLG_CANCEL,
                            Role::Button,
                            "Keep Data",
                        ))
                        .style(chip_style(pal, false)),
                    Rect {
                        x: dlg_r.x + 20.0,
                        y: dlg_r.y + 92.0,
                        width: 130.0,
                        height: 36.0,
                    },
                );
                place_part(
                    tree,
                    PartSpec::new(ID_ADLG_CONFIRM)
                        .z_index(26)
                        .interactive(true)
                        .text("Delete Now")
                        .semantics(SemanticsNode::new(
                            ID_ADLG_CONFIRM,
                            Role::Button,
                            "Delete Now",
                        ))
                        .style(pal.btn_style.clone()),
                    Rect {
                        x: dlg_r.x + 190.0,
                        y: dlg_r.y + 92.0,
                        width: 130.0,
                        height: 36.0,
                    },
                );
            }
        }

        PrimitiveDemo::Sheet => {
            place_part(
                tree,
                PartSpec::new(ID_SHEET_OPEN)
                    .interactive(true)
                    .text(if s.sheet.is_open() {
                        "Close Right Sheet"
                    } else {
                        "Open Spring Sheet →"
                    })
                    .semantics(SemanticsNode::new(
                        ID_SHEET_OPEN,
                        Role::Button,
                        "Toggle Sheet",
                    ))
                    .style(pal.btn_style.clone()),
                Rect {
                    x,
                    y,
                    width: 220.0,
                    height: 40.0,
                },
            );
            place_label(
                tree,
                NodeId(3903),
                Rect {
                    x,
                    y: y + 54.0,
                    width: 420.0,
                    height: 24.0,
                },
                format!(
                    "Spring progress: {:.2} (0.0 = đóng, 1.0 = mở)",
                    s.sheet.slide_progress()
                ),
                pal.fg_muted,
                13.0,
                false,
            );
            if s.sheet.is_open() || s.sheet.slide_progress() > 0.01 {
                let w = 240.0;
                let offset = (1.0 - s.sheet.slide_progress() as f64) * w;
                let sh_r = Rect {
                    x: r.x + r.width - w - 12.0 + offset,
                    y: r.y + 12.0,
                    width: w,
                    height: (r.height - 24.0).max(160.0),
                };
                s.sheet_rect = sh_r;
                if let Some(sem) = s
                    .sheet
                    .semantics_node("Details Drawer", sh_r, [ID_SHEET_CLOSE])
                {
                    place_part(
                        tree,
                        PartSpec::new(ID_SHEET)
                            .z_index(25)
                            .interactive(true)
                            .semantics(sem)
                            .style(pal.dialog_style.clone()),
                        sh_r,
                    );
                }
                place_part(
                    tree,
                    PartSpec::new(ID_SHEET_CLOSE)
                        .z_index(26)
                        .interactive(true)
                        .text("Close Drawer")
                        .semantics(SemanticsNode::new(
                            ID_SHEET_CLOSE,
                            Role::Button,
                            "Close Drawer",
                        ))
                        .style(chip_style(pal, true)),
                    Rect {
                        x: sh_r.x + 16.0,
                        y: sh_r.y + 20.0,
                        width: w - 32.0,
                        height: 36.0,
                    },
                );
            }
        }

        PrimitiveDemo::Popover => {
            let trig_r = Rect {
                x,
                y,
                width: 180.0,
                height: 38.0,
            };
            let pop_r = Rect {
                x,
                y: y + 46.0,
                width: 260.0,
                height: 100.0,
            };
            let nodes =
                s.popover
                    .semantics_nodes("Quick Settings", "Settings Popover", trig_r, pop_r);
            for n in nodes {
                if n.id == ID_POP_TRIG {
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .interactive(true)
                            .text("Toggle Popover")
                            .semantics(n)
                            .style(pal.btn_style.clone()),
                        trig_r,
                    );
                } else {
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .z_index(22)
                            .interactive(true)
                            .semantics(n)
                            .style(pal.dialog_style.clone()),
                        pop_r,
                    );
                }
            }
            if s.popover.is_open() {
                place_part(
                    tree,
                    PartSpec::new(ID_POP_ACTION)
                        .z_index(23)
                        .interactive(true)
                        .text("Done (Close Popover)")
                        .semantics(SemanticsNode::new(
                            ID_POP_ACTION,
                            Role::Button,
                            "Close Popover",
                        ))
                        .style(chip_style(pal, true)),
                    Rect {
                        x: pop_r.x + 16.0,
                        y: pop_r.y + 48.0,
                        width: 228.0,
                        height: 34.0,
                    },
                );
            }
        }

        PrimitiveDemo::AccordionCollapsible => {
            let acc_r = Rect {
                x,
                y,
                width: 420.0,
                height: 150.0,
            };
            let nodes = s.accordion.semantics_nodes(
                ID_ACCORDION,
                "FAQ Accordion",
                |id| match id {
                    NodeId(3041) => "1. Tại sao dùng kiến trúc Sans-I/O?".into(),
                    NodeId(3043) => "2. Exact Pixel Damage hoạt động ra sao?".into(),
                    _ => "Chi tiết".into(),
                },
                |id| match id {
                    NodeId(3041) => Rect {
                        x,
                        y,
                        width: 420.0,
                        height: 34.0,
                    },
                    NodeId(3042) => Rect {
                        x,
                        y: y + 36.0,
                        width: 420.0,
                        height: 36.0,
                    },
                    NodeId(3043) => Rect {
                        x,
                        y: y + 80.0,
                        width: 420.0,
                        height: 34.0,
                    },
                    _ => Rect {
                        x,
                        y: y + 116.0,
                        width: 420.0,
                        height: 36.0,
                    },
                },
            );
            for n in nodes {
                if n.id == ID_ACCORDION {
                    place_semantics_container(tree, n, acc_r);
                } else if n.role == Role::Button {
                    let b = n.bounds;
                    let open = n.expanded == Some(true);
                    let lbl = format!("{} {}", if open { "▼" } else { "▶" }, n.label);
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .interactive(true)
                            .text(lbl)
                            .semantics(n)
                            .style(chip_style(pal, open)),
                        b,
                    );
                } else {
                    let b = n.bounds;
                    let body = if n.id == NodeId(3042) {
                        "InputEvent -> State -> Vec<Effect>: 0 callback, 0 deps, test 0.00s!"
                    } else {
                        "Chỉ vẽ lại đúng DamageRect trên GPU scissor & CPU sub-tile."
                    };
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .text(body)
                            .semantics(n)
                            .style(pal.card_style.clone()),
                        b,
                    );
                }
            }

            let col_trig = Rect {
                x,
                y: y + 170.0,
                width: 260.0,
                height: 34.0,
            };
            let col_body = Rect {
                x,
                y: y + 208.0,
                width: 420.0,
                height: 34.0,
            };
            let cnodes = s.collapsible.semantics_nodes(
                "Toggle Collapsible",
                "Extra Info",
                col_trig,
                col_body,
                [],
            );
            for n in cnodes {
                if n.id == ID_COLLAPSE_TRIG {
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .interactive(true)
                            .text(if s.collapsible.is_open() {
                                "Collapsible: Mở ▼"
                            } else {
                                "Collapsible: Đóng ▶"
                            })
                            .semantics(n)
                            .style(pal.switch_style.clone()),
                        col_trig,
                    );
                } else {
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .text("Nội dung Collapsible độc lập!")
                            .semantics(n)
                            .style(pal.card_style.clone()),
                        col_body,
                    );
                }
            }
        }

        PrimitiveDemo::Tooltip => {
            place_part(
                tree,
                PartSpec::new(ID_TIP1_TRIG)
                    .interactive(true)
                    .text("Hover me (Tooltip 1)")
                    .semantics(SemanticsNode::new(
                        ID_TIP1_TRIG,
                        Role::Button,
                        "Tooltip Trigger 1",
                    ))
                    .style(pal.btn_style.clone()),
                Rect {
                    x,
                    y,
                    width: 180.0,
                    height: 38.0,
                },
            );
            place_part(
                tree,
                PartSpec::new(ID_TIP2_TRIG)
                    .interactive(true)
                    .text("Hover next (SkipDelay!)")
                    .semantics(SemanticsNode::new(
                        ID_TIP2_TRIG,
                        Role::Button,
                        "Tooltip Trigger 2",
                    ))
                    .style(chip_style(pal, false)),
                Rect {
                    x: x + 196.0,
                    y,
                    width: 200.0,
                    height: 38.0,
                },
            );
            if let Some(sem) = s.tooltip1.semantics_node(
                "Mở sau 250ms HoverIntent",
                Rect {
                    x,
                    y: y + 46.0,
                    width: 220.0,
                    height: 32.0,
                },
            ) {
                let b = sem.bounds;
                place_part(
                    tree,
                    PartSpec::new(sem.id)
                        .z_index(20)
                        .text("Mở sau 250ms HoverIntent")
                        .semantics(sem)
                        .style(pal.dialog_style.clone()),
                    b,
                );
            }
            if let Some(sem) = s.tooltip2.semantics_node(
                "SkipDelayGroup: mở 0ms!",
                Rect {
                    x: x + 196.0,
                    y: y + 46.0,
                    width: 220.0,
                    height: 32.0,
                },
            ) {
                let b = sem.bounds;
                place_part(
                    tree,
                    PartSpec::new(sem.id)
                        .z_index(20)
                        .text("SkipDelayGroup: mở 0ms!")
                        .semantics(sem)
                        .style(pal.dialog_style.clone()),
                    b,
                );
            }
        }

        PrimitiveDemo::HoverCard => {
            s.hc_trig_rect = Rect {
                x,
                y,
                width: 200.0,
                height: 36.0,
            };
            s.hc_card_rect = Rect {
                x: x + 30.0,
                y: y + 54.0,
                width: 280.0,
                height: 96.0,
            };
            place_part(
                tree,
                PartSpec::new(ID_HC_TRIG)
                    .interactive(true)
                    .text("@native-ui (HoverCard)")
                    .semantics(SemanticsNode::new(
                        ID_HC_TRIG,
                        Role::Link,
                        "Native UI Author",
                    ))
                    .style(pal.btn_style.clone()),
                s.hc_trig_rect,
            );
            if let Some(sem) = s.hover_card.semantics_node("Author Card", s.hc_card_rect) {
                place_part(
                    tree,
                    PartSpec::new(sem.id)
                        .z_index(22)
                        .interactive(true)
                        .text("SafePolygon giữ thẻ mở khi lia chuột chéo!")
                        .semantics(sem)
                        .style(pal.dialog_style.clone()),
                    s.hc_card_rect,
                );
            }
        }

        PrimitiveDemo::NavigationMenu => {
            let bar_r = Rect {
                x,
                y,
                width: 460.0,
                height: 38.0,
            };
            let trig_rs = [
                Rect {
                    x,
                    y,
                    width: 145.0,
                    height: 36.0,
                },
                Rect {
                    x: x + 153.0,
                    y,
                    width: 145.0,
                    height: 36.0,
                },
                Rect {
                    x: x + 306.0,
                    y,
                    width: 150.0,
                    height: 36.0,
                },
            ];
            s.nav_vp_rect = Rect {
                x,
                y: y + 46.0,
                width: 456.0,
                height: 100.0,
            };
            let nodes =
                s.nav_menu
                    .semantics_nodes("Top Navigation", bar_r, &trig_rs, s.nav_vp_rect);
            for n in nodes {
                if n.id == ID_NAVMENU {
                    place_semantics_container(tree, n, bar_r);
                } else if n.role == Role::Button {
                    let b = n.bounds;
                    let open = n.expanded == Some(true);
                    let lbl = n.label.clone();
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .interactive(true)
                            .text(lbl)
                            .semantics(n)
                            .style(chip_style(pal, open)),
                        b,
                    );
                } else {
                    let lbl = format!(
                        "Mega-Menu Viewport: {} — rê chuột tự do qua SafePolygon!",
                        n.label
                    );
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .z_index(20)
                            .interactive(true)
                            .text(lbl)
                            .semantics(n)
                            .style(pal.dialog_style.clone()),
                        s.nav_vp_rect,
                    );
                }
            }
        }

        PrimitiveDemo::MenuBarContext => {
            let bar_r = Rect {
                x,
                y,
                width: 220.0,
                height: 34.0,
            };
            let nodes = s
                .menu_bar
                .semantics_nodes("App MenuBar", bar_r, |id| match id {
                    NodeId(4031) => Rect {
                        x,
                        y,
                        width: 90.0,
                        height: 32.0,
                    },
                    NodeId(4039) => Rect {
                        x: x + 98.0,
                        y,
                        width: 90.0,
                        height: 32.0,
                    },
                    NodeId(4032) => Rect {
                        x,
                        y: y + 36.0,
                        width: 180.0,
                        height: 104.0,
                    },
                    NodeId(4033) => Rect {
                        x: x + 4.0,
                        y: y + 40.0,
                        width: 172.0,
                        height: 30.0,
                    },
                    NodeId(4034) => Rect {
                        x: x + 4.0,
                        y: y + 72.0,
                        width: 172.0,
                        height: 30.0,
                    },
                    NodeId(4035) => Rect {
                        x: x + 4.0,
                        y: y + 104.0,
                        width: 172.0,
                        height: 30.0,
                    },
                    NodeId(4036) => Rect {
                        x: x + 184.0,
                        y: y + 100.0,
                        width: 140.0,
                        height: 70.0,
                    },
                    NodeId(4037) => Rect {
                        x: x + 188.0,
                        y: y + 104.0,
                        width: 132.0,
                        height: 30.0,
                    },
                    NodeId(4038) => Rect {
                        x: x + 188.0,
                        y: y + 136.0,
                        width: 132.0,
                        height: 30.0,
                    },
                    NodeId(4040) => Rect {
                        x: x + 98.0,
                        y: y + 36.0,
                        width: 170.0,
                        height: 70.0,
                    },
                    NodeId(4041) => Rect {
                        x: x + 102.0,
                        y: y + 40.0,
                        width: 162.0,
                        height: 30.0,
                    },
                    _ => Rect {
                        x: x + 102.0,
                        y: y + 72.0,
                        width: 162.0,
                        height: 30.0,
                    },
                });
            for n in nodes {
                if n.id == ID_MENUBAR {
                    place_semantics_container(tree, n, bar_r);
                } else if n.role == Role::Menu {
                    let b = n.bounds;
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .z_index(22)
                            .semantics(n)
                            .style(pal.dialog_style.clone()),
                        b,
                    );
                } else {
                    let b = n.bounds;
                    let z = if matches!(n.id, NodeId(4031) | NodeId(4039)) {
                        1
                    } else {
                        23
                    };
                    let checked = n.checked == Some(uicraft_behaviors::CheckedState::Checked);
                    let lbl = if checked {
                        format!("✓ {}", n.label)
                    } else {
                        n.label.to_string()
                    };
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .z_index(z)
                            .interactive(true)
                            .text(lbl)
                            .semantics(n)
                            .style(chip_style(pal, checked)),
                        b,
                    );
                }
            }

            s.ctx_zone_rect = Rect {
                x,
                y: y + 150.0,
                width: 420.0,
                height: 76.0,
            };
            place_part(
                tree,
                PartSpec::new(ID_CTX_AREA)
                    .interactive(true)
                    .text(format!(
                        "Chuột phải vào vùng này (ContextMenu) · {}",
                        s.menu_last
                    ))
                    .style(pal.card_style.clone()),
                s.ctx_zone_rect,
            );
            if s.context_menu.is_open() {
                let p = s.context_menu.anchor_point();
                let cm_r = Rect {
                    x: p.x,
                    y: p.y,
                    width: 185.0,
                    height: 102.0,
                };
                let cnodes = s.context_menu.semantics_nodes(|id| {
                    if id == ID_CTX_MENU {
                        cm_r
                    } else {
                        let i = (id.0.saturating_sub(4052)) as f64;
                        Rect {
                            x: cm_r.x + 4.0,
                            y: cm_r.y + 4.0 + i * 32.0,
                            width: 177.0,
                            height: 28.0,
                        }
                    }
                });
                for n in cnodes {
                    let b = n.bounds;
                    if n.id == ID_CTX_MENU {
                        place_part(
                            tree,
                            PartSpec::new(n.id)
                                .z_index(28)
                                .semantics(n)
                                .style(pal.dialog_style.clone()),
                            b,
                        );
                    } else {
                        let lbl = n.label.clone();
                        place_part(
                            tree,
                            PartSpec::new(n.id)
                                .z_index(29)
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

        PrimitiveDemo::TextInputArea => {
            place_part(
                tree,
                PartSpec::new(ID_TEXT_INPUT)
                    .interactive(true)
                    .text_input(true)
                    .text(s.text_input.text().to_string())
                    .semantics(
                        s.text_input
                            .semantics_node("Project Title", Rect::default()),
                    )
                    .style(pal.input_style.clone()),
                Rect {
                    x,
                    y,
                    width: 380.0,
                    height: 40.0,
                },
            );
            place_part(
                tree,
                PartSpec::new(ID_TEXT_AREA)
                    .interactive(true)
                    .text_input(true)
                    .text(s.text_area.text().replace('\n', " ↵ "))
                    .semantics(s.text_area.semantics_node("Description", Rect::default()))
                    .style(pal.input_style.clone()),
                Rect {
                    x,
                    y: y + 56.0,
                    width: 440.0,
                    height: 74.0,
                },
            );
        }

        PrimitiveDemo::PasswordInput => {
            place_part(
                tree,
                PartSpec::new(ID_PASS_INPUT)
                    .interactive(true)
                    .text_input(true)
                    .text(s.password.display_text())
                    .semantics(s.password.semantics_node("API Secret", Rect::default()))
                    .style(pal.input_style.clone()),
                Rect {
                    x,
                    y,
                    width: 300.0,
                    height: 40.0,
                },
            );
            place_part(
                tree,
                PartSpec::new(ID_PASS_REVEAL)
                    .interactive(true)
                    .text(if s.password.is_revealed() {
                        "Ẩn"
                    } else {
                        "Hiện"
                    })
                    .semantics(SemanticsNode::new(
                        ID_PASS_REVEAL,
                        Role::Button,
                        "Toggle Password Visibility",
                    ))
                    .style(chip_style(pal, s.password.is_revealed())),
                Rect {
                    x: x + 310.0,
                    y,
                    width: 76.0,
                    height: 40.0,
                },
            );
        }

        PrimitiveDemo::Editable => {
            let txt = if s.editable.is_editing() {
                format!("✎ {}", s.editable.draft())
            } else {
                s.editable.value().to_string()
            };
            place_part(
                tree,
                PartSpec::new(ID_EDITABLE)
                    .interactive(true)
                    .text_input(s.editable.is_editing())
                    .text(txt)
                    .semantics(s.editable.semantics_node("Document Name", Rect::default()))
                    .style(if s.editable.is_editing() {
                        pal.input_style.clone()
                    } else {
                        pal.card_style.clone()
                    }),
                Rect {
                    x,
                    y,
                    width: 380.0,
                    height: 42.0,
                },
            );
            place_label(
                tree,
                NodeId(5901),
                Rect {
                    x,
                    y: y + 56.0,
                    width: 420.0,
                    height: 24.0,
                },
                if s.editable.is_editing() {
                    "Đang sửa: Enter để lưu, Escape để hủy.".into()
                } else {
                    format!("Giá trị đã lưu: \"{}\"", s.editable.value())
                },
                pal.fg_muted,
                13.0,
                false,
            );
        }

        PrimitiveDemo::TagsInput => {
            let grp_r = Rect {
                x,
                y,
                width: 460.0,
                height: 96.0,
            };
            let in_r = Rect {
                x,
                y: y + 48.0,
                width: 300.0,
                height: 38.0,
            };
            let nodes = s.tags_input.semantics_nodes("Tags", grp_r, in_r);
            let mut tag_i = 0usize;
            for n in nodes {
                if n.id == ID_TAGS_GROUP {
                    place_semantics_container(tree, n, grp_r);
                } else if n.id == ID_TAGS_INPUT {
                    let txt = if s.tags_input.input_text().is_empty() {
                        "Gõ tag + Enter hoặc dấu `,`...".to_string()
                    } else {
                        s.tags_input.input_text().to_string()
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
                } else {
                    let hi = s.tags_input.highlighted_tag() == Some(tag_i);
                    let lbl = format!(
                        "{} ×",
                        s.tags_input
                            .tags()
                            .get(tag_i)
                            .map_or("", |t| t.value.as_str())
                    );
                    let tr = Rect {
                        x: x + (tag_i as f64) * 96.0,
                        y,
                        width: 88.0,
                        height: 32.0,
                    };
                    tag_i += 1;
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .interactive(true)
                            .text(lbl)
                            .semantics(n)
                            .style(chip_style(pal, hi)),
                        tr,
                    );
                }
            }
        }

        PrimitiveDemo::OtpInput => {
            let grp_r = Rect {
                x,
                y,
                width: 340.0,
                height: 50.0,
            };
            let nodes = s.otp_input.semantics_nodes("OTP 6 Digits", |id| {
                if id == ID_OTP_GROUP {
                    grp_r
                } else {
                    let i = (id.0.saturating_sub(5041)) as f64;
                    Rect {
                        x: x + i * 54.0,
                        y,
                        width: 46.0,
                        height: 48.0,
                    }
                }
            });
            for n in nodes {
                if n.id == ID_OTP_GROUP {
                    place_semantics_container(tree, n, grp_r);
                } else {
                    let b = n.bounds;
                    let idx = (n.id.0.saturating_sub(5041)) as usize;
                    let ch = s
                        .otp_input
                        .slot_value(idx)
                        .map(|c| c.to_string())
                        .unwrap_or_else(|| "·".into());
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .interactive(true)
                            .text_input(true)
                            .text(ch)
                            .semantics(n)
                            .style(pal.input_style.clone()),
                        b,
                    );
                }
            }
            place_label(
                tree,
                NodeId(5902),
                Rect {
                    x,
                    y: y + 64.0,
                    width: 340.0,
                    height: 24.0,
                },
                format!("Mã OTP hiện tại: \"{}\"", s.otp_input.code()),
                pal.fg_muted,
                13.0,
                false,
            );
        }

        PrimitiveDemo::CodeEditorLab => {
            // 1. Dải minh họa Rich Text + Color Emoji + Subpixel LCD AA
            let fg = pal.fg;
            let acc = pal.accent;
            let suc = pal.success;
            let card_bg = pal.surface_hover;
            place_part(
                tree,
                PartSpec::new(NodeId(5910)).render_slot(move |cx, rect, _| {
                    cx.fill_rounded_rect(rect, 8.0, card_bg);
                    let runs = vec![
                        TextRun::new(
                            "RichText ",
                            TextStyle::new(14.0, (fg.r, fg.g, fg.b))
                                .weight(700)
                                .subpixel(SubpixelMode::Rgb),
                        ),
                        TextRun::new(
                            "Rope O(log N)",
                            TextStyle::new(13.5, (acc.r, acc.g, acc.b))
                                .family(FontFamily::Monospace)
                                .underline(true),
                        )
                        .with_bg(Color::from_rgba8(acc.r, acc.g, acc.b, 42)),
                        TextRun::new(
                            " · Color Emoji 🚀🇻🇳✨ · ",
                            TextStyle::new(13.5, (suc.r, suc.g, suc.b)).italic(true),
                        ),
                        TextRun::new(
                            "cũ",
                            TextStyle::new(13.0, (148, 163, 184)).strikethrough(true),
                        ),
                    ];
                    cx.draw_rich_text(
                        Rect {
                            x: rect.x + 10.0,
                            y: rect.y + 8.0,
                            width: rect.width - 20.0,
                            height: rect.height - 12.0,
                        },
                        runs,
                        TextAlign::Left,
                        TextOverflow::Ellipsis,
                    );
                }),
                Rect {
                    x,
                    y,
                    width: 495.0,
                    height: 36.0,
                },
            );

            // 2. Thanh công cụ Multi-Cursor & Jump 50k
            let btns = [
                (ID_CODE_ADD_CURSOR, "+ Cursor Below", 122.0),
                (ID_CODE_INSERT_MUT, "Type \"mut \"", 112.0),
                (ID_CODE_UNDO, "Undo O(log N)", 118.0),
                (ID_CODE_JUMP_50K, "Jump #50,000", 120.0),
            ];
            let mut bx = x;
            for (bid, lbl, bw) in btns {
                place_part(
                    tree,
                    PartSpec::new(bid)
                        .interactive(true)
                        .text(lbl)
                        .semantics(SemanticsNode::new(bid, Role::Button, lbl))
                        .style(chip_style(pal, false)),
                    Rect {
                        x: bx,
                        y: y + 44.0,
                        width: bw,
                        height: 30.0,
                    },
                );
                bx += bw + 8.0;
            }

            // 3. Khung 100,000-line Virtual Rope CodeEditor với Line Numbers + RustSyntaxHighlighter + Multi-Cursor
            let ed_rect = Rect {
                x,
                y: y + 84.0,
                width: 495.0,
                height: 152.0,
            };
            let vis_lines = s.code_editor.visible_lines(ed_rect.height, 1);
            let scroll_y = s.code_editor.scroll_y();
            let lh = s.code_editor.line_height();
            let cursors: Vec<(usize, usize)> = s
                .code_editor
                .cursors()
                .iter()
                .map(|c| (c.anchor, c.head))
                .collect();
            let line_count = s.code_editor.line_count();
            let cursor_count = cursors.len();
            let bg = pal.surface;
            let gutter_bg = pal.surface_hover;
            let muted = pal.fg_muted;
            let border = pal.border;
            let mut hl = RustSyntaxHighlighter;
            let pre_runs: Vec<(usize, usize, usize, Vec<TextRun>)> = vis_lines
                .into_iter()
                .map(|vl| {
                    let spans = hl.highlight_line(vl.line_index, &vl.text);
                    let runs: Vec<TextRun> = spans
                        .into_iter()
                        .map(|sp| {
                            let rgb = match sp.kind {
                                SyntaxTokenKind::Keyword => (192, 132, 252),
                                SyntaxTokenKind::TypeName => (56, 189, 248),
                                SyntaxTokenKind::Function => (96, 165, 250),
                                SyntaxTokenKind::StringLit => (74, 222, 128),
                                SyntaxTokenKind::NumberLit => (251, 146, 60),
                                SyntaxTokenKind::Comment => (muted.r, muted.g, muted.b),
                                SyntaxTokenKind::Macro => (250, 204, 21),
                                SyntaxTokenKind::Attribute => (244, 114, 182),
                                SyntaxTokenKind::Operator => (148, 163, 184),
                                SyntaxTokenKind::Plain => (fg.r, fg.g, fg.b),
                            };
                            let mut st = TextStyle::new(12.5, rgb).family(FontFamily::Monospace);
                            if sp.kind == SyntaxTokenKind::Comment {
                                st = st.italic(true);
                            }
                            TextRun::new(vl.text[sp.start..sp.end].to_string(), st)
                        })
                        .collect();
                    (vl.line_index, vl.byte_start, vl.byte_end, runs)
                })
                .collect();

            place_part(
                tree,
                PartSpec::new(ID_CODE_EDITOR)
                    .interactive(true)
                    .text_input(true)
                    .semantics(
                        s.code_editor
                            .semantics_node("100k Rope CodeEditor", ed_rect),
                    )
                    .render_slot(move |cx, rect, _| {
                        cx.push_rounded_clip(rect, 8.0);
                        cx.fill_rounded_rect(rect, 8.0, bg);
                        cx.fill_rounded_rect(
                            Rect {
                                x: rect.x,
                                y: rect.y,
                                width: 52.0,
                                height: rect.height,
                            },
                            0.0,
                            gutter_bg,
                        );
                        let num_st = TextStyle::new(11.5, (muted.r, muted.g, muted.b))
                            .family(FontFamily::Monospace);
                        for (lidx, bs, be, runs) in &pre_runs {
                            let ry = rect.y + (*lidx as f64 * lh) - scroll_y;
                            let has_cur = cursors.iter().any(|&(_, h)| h >= *bs && h <= *be);
                            if has_cur {
                                cx.fill_rounded_rect(
                                    Rect {
                                        x: rect.x + 52.0,
                                        y: ry,
                                        width: rect.width - 52.0,
                                        height: lh,
                                    },
                                    0.0,
                                    Color::from_rgba8(acc.r, acc.g, acc.b, 35),
                                );
                            }
                            cx.draw_text_aligned(
                                Rect {
                                    x: rect.x + 2.0,
                                    y: ry,
                                    width: 44.0,
                                    height: lh,
                                },
                                format!("{}", lidx + 1),
                                num_st,
                                TextAlign::Right,
                            );
                            if !runs.is_empty() {
                                cx.draw_rich_text(
                                    Rect {
                                        x: rect.x + 58.0,
                                        y: ry,
                                        width: rect.width - 64.0,
                                        height: lh,
                                    },
                                    runs.clone(),
                                    TextAlign::Left,
                                    TextOverflow::Clip,
                                );
                            }
                        }
                        cx.pop_clip();
                        cx.stroke_rounded_rect(rect, 8.0, 1.0, border);
                    }),
                ed_rect,
            );
            place_label(
                tree,
                NodeId(5911),
                Rect {
                    x,
                    y: y + 242.0,
                    width: 495.0,
                    height: 22.0,
                },
                format!(
                    "Rope: {} dòng · {} con trỏ Multi-Cursor · Cuộn chuột hoặc bấm nút trên để thử!",
                    line_count, cursor_count
                ),
                pal.fg_muted,
                12.5,
                false,
            );
        }

        PrimitiveDemo::Sliders => {
            s.slider_rect = Rect {
                x,
                y: y + 12.0,
                width: 360.0,
                height: 28.0,
            };
            let val = s.slider.value();
            let frac = (val / 100.0).clamp(0.0, 1.0);
            let accent = pal.accent;
            let track_bg = pal.surface_hover;
            let fg = pal.fg;
            place_part(
                tree,
                PartSpec::new(ID_SLIDER)
                    .interactive(true)
                    .semantics(s.slider.semantics_node("Master Volume", s.slider_rect))
                    .render_slot(move |cx, rect, state| {
                        let ty = rect.y + rect.height * 0.5 - 4.0;
                        cx.fill_rounded_rect(
                            Rect {
                                x: rect.x,
                                y: ty,
                                width: rect.width,
                                height: 8.0,
                            },
                            4.0,
                            track_bg,
                        );
                        cx.fill_rounded_rect(
                            Rect {
                                x: rect.x,
                                y: ty,
                                width: rect.width * frac,
                                height: 8.0,
                            },
                            4.0,
                            accent,
                        );
                        let tx = rect.x + rect.width * frac - 9.0;
                        cx.fill_rounded_rect(
                            Rect {
                                x: tx,
                                y: ty - 5.0,
                                width: 18.0,
                                height: 18.0,
                            },
                            9.0,
                            fg,
                        );
                        if state.is_focus_visible() {
                            cx.stroke_rounded_rect(
                                Rect {
                                    x: tx - 2.0,
                                    y: ty - 7.0,
                                    width: 22.0,
                                    height: 22.0,
                                },
                                11.0,
                                2.0,
                                accent,
                            );
                        }
                    }),
                s.slider_rect,
            );
            place_label(
                tree,
                NodeId(6901),
                Rect {
                    x: x + 374.0,
                    y: y + 14.0,
                    width: 90.0,
                    height: 24.0,
                },
                format!("{val:.0}%"),
                pal.fg,
                13.0,
                true,
            );

            s.rslider_rect = Rect {
                x,
                y: y + 76.0,
                width: 360.0,
                height: 28.0,
            };
            let lo = s.range_slider.low();
            let hi = s.range_slider.high();
            let f_lo = (lo / 100.0).clamp(0.0, 1.0);
            let f_hi = (hi / 100.0).clamp(0.0, 1.0);
            let suc = pal.success;
            place_part(
                tree,
                PartSpec::new(NodeId(6902)).render_slot(move |cx, rect, _| {
                    let ty = rect.y + rect.height * 0.5 - 4.0;
                    cx.fill_rounded_rect(
                        Rect {
                            x: rect.x,
                            y: ty,
                            width: rect.width,
                            height: 8.0,
                        },
                        4.0,
                        track_bg,
                    );
                    cx.fill_rounded_rect(
                        Rect {
                            x: rect.x + rect.width * f_lo,
                            y: ty,
                            width: rect.width * (f_hi - f_lo),
                            height: 8.0,
                        },
                        4.0,
                        suc,
                    );
                }),
                s.rslider_rect,
            );
            let lo_r = Rect {
                x: s.rslider_rect.x + s.rslider_rect.width * f_lo - 10.0,
                y: s.rslider_rect.y + 4.0,
                width: 20.0,
                height: 20.0,
            };
            let hi_r = Rect {
                x: s.rslider_rect.x + s.rslider_rect.width * f_hi - 10.0,
                y: s.rslider_rect.y + 4.0,
                width: 20.0,
                height: 20.0,
            };
            let rnodes = s
                .range_slider
                .semantics_nodes("Min Price", "Max Price", lo_r, hi_r);
            for n in rnodes {
                let b = n.bounds;
                place_part(
                    tree,
                    PartSpec::new(n.id)
                        .z_index(2)
                        .interactive(true)
                        .semantics(n)
                        .style(chip_style(pal, true)),
                    b,
                );
            }
            place_label(
                tree,
                NodeId(6903),
                Rect {
                    x: x + 374.0,
                    y: y + 78.0,
                    width: 110.0,
                    height: 24.0,
                },
                format!("{lo:.0}..{hi:.0}"),
                pal.fg,
                13.0,
                true,
            );
        }

        PrimitiveDemo::NumberInput => {
            place_part(
                tree,
                PartSpec::new(ID_NUM_DEC)
                    .interactive(true)
                    .text("−")
                    .semantics(SemanticsNode::new(ID_NUM_DEC, Role::Button, "Decrease"))
                    .style(chip_style(pal, false)),
                Rect {
                    x,
                    y,
                    width: 42.0,
                    height: 40.0,
                },
            );
            place_part(
                tree,
                PartSpec::new(ID_NUM_INPUT)
                    .interactive(true)
                    .text_input(true)
                    .text(format!("{:.0}", s.number_input.value()))
                    .semantics(
                        s.number_input
                            .semantics_node("Worker Threads", Rect::default()),
                    )
                    .style(pal.input_style.clone()),
                Rect {
                    x: x + 48.0,
                    y,
                    width: 120.0,
                    height: 40.0,
                },
            );
            place_part(
                tree,
                PartSpec::new(ID_NUM_INC)
                    .interactive(true)
                    .text("+")
                    .semantics(SemanticsNode::new(ID_NUM_INC, Role::Button, "Increase"))
                    .style(chip_style(pal, true)),
                Rect {
                    x: x + 174.0,
                    y,
                    width: 42.0,
                    height: 40.0,
                },
            );
        }

        PrimitiveDemo::TimeField => {
            place_part(
                tree,
                PartSpec::new(ID_TIME_FIELD)
                    .interactive(true)
                    .text_input(true)
                    .text(format!(
                        "{}  [{:?}]",
                        s.time_field.formatted(),
                        s.time_field.active_segment()
                    ))
                    .semantics(
                        s.time_field
                            .semantics_node("Schedule Time", Rect::default()),
                    )
                    .style(pal.input_style.clone()),
                Rect {
                    x,
                    y,
                    width: 280.0,
                    height: 42.0,
                },
            );
        }

        PrimitiveDemo::RatingGroup => {
            s.rating_rect = Rect {
                x,
                y,
                width: 220.0,
                height: 40.0,
            };
            let disp = s.rating.display_value();
            let accent = pal.accent;
            let muted = pal.surface_hover;
            place_part(
                tree,
                PartSpec::new(ID_RATING)
                    .interactive(true)
                    .semantics(s.rating.semantics_node("Library Rating", s.rating_rect))
                    .render_slot(move |cx, rect, _| {
                        for i in 0..5 {
                            let sx = rect.x + i as f64 * 44.0;
                            let fill = (disp - i as f64).clamp(0.0, 1.0);
                            cx.fill_rounded_rect(
                                Rect {
                                    x: sx,
                                    y: rect.y + 4.0,
                                    width: 34.0,
                                    height: 32.0,
                                },
                                8.0,
                                muted,
                            );
                            if fill > 0.0 {
                                cx.fill_rounded_rect(
                                    Rect {
                                        x: sx,
                                        y: rect.y + 4.0,
                                        width: 34.0 * fill,
                                        height: 32.0,
                                    },
                                    8.0,
                                    accent,
                                );
                            }
                            cx.draw_text_centered(
                                Rect {
                                    x: sx,
                                    y: rect.y + 4.0,
                                    width: 34.0,
                                    height: 32.0,
                                },
                                "★",
                                TextStyle::new(16.0, (255, 255, 255)).bold(true),
                            );
                        }
                    }),
                s.rating_rect,
            );
            place_label(
                tree,
                NodeId(6904),
                Rect {
                    x: x + 234.0,
                    y: y + 8.0,
                    width: 120.0,
                    height: 24.0,
                },
                format!("{disp:.1} / 5.0"),
                pal.fg,
                14.0,
                true,
            );
        }

        PrimitiveDemo::Resizable => {
            let left_w = s.resizable.primary_size();
            let total_w = 460.0_f64;
            place_part(
                tree,
                PartSpec::new(NodeId(6905))
                    .text(format!("Left ({left_w:.0}px)"))
                    .style(pal.card_style.clone()),
                Rect {
                    x,
                    y,
                    width: left_w,
                    height: 140.0,
                },
            );
            let handle_r = Rect {
                x: x + left_w + 2.0,
                y,
                width: 12.0,
                height: 140.0,
            };
            place_part(
                tree,
                PartSpec::new(ID_RESIZABLE)
                    .interactive(true)
                    .semantics(s.resizable.semantics_node("Pane Splitter", handle_r))
                    .style(chip_style(pal, true)),
                handle_r,
            );
            let right_w = (total_w - left_w - 16.0).max(60.0);
            place_part(
                tree,
                PartSpec::new(NodeId(6906))
                    .text(format!("Right ({right_w:.0}px)"))
                    .style(pal.card_style.clone()),
                Rect {
                    x: x + left_w + 16.0,
                    y,
                    width: right_w,
                    height: 140.0,
                },
            );
        }

        PrimitiveDemo::ColorPicker => {
            s.color_area_rect = Rect {
                x,
                y,
                width: 170.0,
                height: 130.0,
            };
            s.color_hue_rect = Rect {
                x: x + 186.0,
                y,
                width: 26.0,
                height: 130.0,
            };
            s.color_alpha_rect = Rect {
                x: x + 224.0,
                y,
                width: 26.0,
                height: 130.0,
            };
            let hsv = s.color_picker.color();
            let (cr, cg, cb) = hsv.to_rgb8();
            let cur_col = Color::from_rgba8(cr, cg, cb, (hsv.a * 255.0).round() as u8);
            let pure_hue = uicraft_behaviors::HsvColor::new(hsv.h, 1.0, 1.0, 1.0).to_rgb8();
            let pure_col = Color::from_rgb8(pure_hue.0, pure_hue.1, pure_hue.2);

            let cnodes =
                s.color_picker
                    .semantics_nodes(ID_COLOR_GRP, "Accent Color", |id| match id {
                        ID_COLOR_AREA => s.color_area_rect,
                        ID_COLOR_HUE => s.color_hue_rect,
                        ID_COLOR_ALPHA => s.color_alpha_rect,
                        _ => Rect {
                            x,
                            y,
                            width: 260.0,
                            height: 130.0,
                        },
                    });
            for n in cnodes {
                if n.id == ID_COLOR_GRP {
                    place_semantics_container(
                        tree,
                        n,
                        Rect {
                            x,
                            y,
                            width: 260.0,
                            height: 130.0,
                        },
                    );
                } else if n.id == ID_COLOR_AREA {
                    let sx = hsv.s;
                    let sy = 1.0 - hsv.v;
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .interactive(true)
                            .semantics(n)
                            .render_slot(move |cx, rect, _| {
                                cx.fill_linear_gradient(
                                    rect,
                                    8.0,
                                    0.0,
                                    Color::from_rgb8(255, 255, 255),
                                    pure_col,
                                );
                                cx.fill_linear_gradient(
                                    rect,
                                    8.0,
                                    std::f32::consts::FRAC_PI_2,
                                    Color::from_rgba8(0, 0, 0, 0),
                                    Color::from_rgba8(0, 0, 0, 220),
                                );
                                let px = rect.x + rect.width * sx - 5.0;
                                let py = rect.y + rect.height * sy - 5.0;
                                cx.stroke_rounded_rect(
                                    Rect {
                                        x: px,
                                        y: py,
                                        width: 10.0,
                                        height: 10.0,
                                    },
                                    5.0,
                                    2.0,
                                    Color::from_rgb8(255, 255, 255),
                                );
                            }),
                        s.color_area_rect,
                    );
                } else if n.id == ID_COLOR_HUE {
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .interactive(true)
                            .semantics(n)
                            .render_slot(move |cx, rect, _| {
                                cx.fill_linear_gradient(
                                    rect,
                                    6.0,
                                    std::f32::consts::FRAC_PI_2,
                                    Color::from_rgb8(255, 0, 0),
                                    Color::from_rgb8(0, 128, 255),
                                );
                                let py = rect.y + rect.height * (hsv.h / 360.0) - 3.0;
                                cx.fill_rounded_rect(
                                    Rect {
                                        x: rect.x - 2.0,
                                        y: py,
                                        width: rect.width + 4.0,
                                        height: 6.0,
                                    },
                                    3.0,
                                    Color::from_rgb8(255, 255, 255),
                                );
                            }),
                        s.color_hue_rect,
                    );
                } else {
                    place_part(
                        tree,
                        PartSpec::new(n.id)
                            .interactive(true)
                            .semantics(n)
                            .render_slot(move |cx, rect, _| {
                                cx.fill_linear_gradient(
                                    rect,
                                    6.0,
                                    std::f32::consts::FRAC_PI_2,
                                    Color::from_rgba8(cr, cg, cb, 255),
                                    Color::from_rgba8(cr, cg, cb, 20),
                                );
                                let py = rect.y + rect.height * (1.0 - hsv.a) - 3.0;
                                cx.fill_rounded_rect(
                                    Rect {
                                        x: rect.x - 2.0,
                                        y: py,
                                        width: rect.width + 4.0,
                                        height: 6.0,
                                    },
                                    3.0,
                                    Color::from_rgb8(255, 255, 255),
                                );
                            }),
                        s.color_alpha_rect,
                    );
                }
            }
            place_part(
                tree,
                PartSpec::new(NodeId(6907)).render_slot(move |cx, rect, _| {
                    cx.fill_rounded_rect(rect, 10.0, cur_col);
                    cx.draw_text_centered(
                        rect,
                        &format!("#{cr:02X}{cg:02X}{cb:02X}"),
                        TextStyle::new(13.0, (255, 255, 255)).bold(true),
                    );
                }),
                Rect {
                    x: x + 270.0,
                    y,
                    width: 110.0,
                    height: 54.0,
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
        PrimitiveDemo::Dialog => {
            if let InputEvent::PointerDown {
                button: PointerButton::Primary,
                target: Some(ID_DLG_OPEN),
                ..
            } = event
            {
                s.dialog_status = "Đang mở (FocusTrap bật)".into();
                return s.dialog.open(Some(ID_DLG_OPEN));
            }
            let e = s.dialog.handle_event(event);
            if e.contains(&Effect::Activated(ID_DLG_CONFIRM)) {
                s.dialog_status = "Đã xác nhận Confirm!".into();
            } else if !s.dialog.is_open() && !e.is_empty() {
                s.dialog_status = "Đã đóng & khôi phục focus".into();
            }
            e
        }
        PrimitiveDemo::AlertDialog => {
            if let InputEvent::PointerDown {
                button: PointerButton::Primary,
                target: Some(ID_ADLG_OPEN),
                ..
            } = event
            {
                s.alert_status = "Đang mở (chặn Esc & click nền)".into();
                return s.alert_dialog.open(Some(ID_ADLG_OPEN));
            }
            let e = s.alert_dialog.handle_event(event);
            if e.contains(&Effect::Activated(ID_ADLG_CONFIRM)) {
                s.alert_status = "Đã xác nhận xóa!".into();
            } else if !s.alert_dialog.is_open() && !e.is_empty() {
                s.alert_status = "Đã hủy an toàn".into();
            }
            e
        }
        PrimitiveDemo::Sheet => {
            if let InputEvent::PointerDown {
                button: PointerButton::Primary,
                target: Some(ID_SHEET_OPEN),
                ..
            } = event
            {
                return if s.sheet.is_open() {
                    s.sheet.close(now)
                } else {
                    s.sheet.open(Some(ID_SHEET_OPEN), now)
                };
            }
            if let InputEvent::PointerDown {
                button: PointerButton::Primary,
                target: Some(ID_SHEET_CLOSE),
                ..
            } = event
            {
                return s.sheet.close(now);
            }
            let mut e = s.sheet.handle_event(event, now, s.sheet_rect);
            if s.sheet.tick(now) {
                e.push(Effect::RequestRedraw);
            }
            e
        }
        PrimitiveDemo::Popover => {
            if let InputEvent::PointerDown {
                button: PointerButton::Primary,
                target: Some(ID_POP_ACTION),
                ..
            } = event
            {
                return s.popover.close(true);
            }
            s.popover.handle_event(event)
        }
        PrimitiveDemo::AccordionCollapsible => {
            let mut e = s.accordion.handle_event(event);
            e.extend(s.collapsible.handle_event(event));
            e
        }
        PrimitiveDemo::Tooltip => {
            let mut e = s.tooltip1.handle_event(event, now, Some(&mut s.skip_delay));
            e.extend(s.tooltip2.handle_event(event, now, Some(&mut s.skip_delay)));
            e
        }
        PrimitiveDemo::HoverCard => {
            let card = s.hover_card.is_open().then_some(s.hc_card_rect);
            s.hover_card.handle_event(event, now, s.hc_trig_rect, card)
        }
        PrimitiveDemo::NavigationMenu => s.nav_menu.handle_event(event, Some(s.nav_vp_rect), now),
        PrimitiveDemo::MenuBarContext => {
            let mut e = s.menu_bar.handle_event(event);
            e.extend(s.context_menu.handle_event(event, s.ctx_zone_rect));
            for ef in &e {
                if let Effect::Activated(id) = *ef {
                    s.menu_last = format!("Đã chạy lệnh NodeId({})", id.0);
                }
            }
            e
        }
        PrimitiveDemo::TextInputArea => {
            let mut e = s.text_input.handle_event(event, now);
            e.extend(s.text_area.handle_event(event, now));
            e
        }
        PrimitiveDemo::CodeEditorLab => {
            if let InputEvent::PointerDown {
                button: PointerButton::Primary,
                target: Some(tid),
                ..
            } = event
            {
                match *tid {
                    ID_CODE_ADD_CURSOR => return s.code_editor.add_cursor_below(),
                    ID_CODE_INSERT_MUT => return s.code_editor.insert_text("mut "),
                    ID_CODE_UNDO => return s.code_editor.undo(),
                    ID_CODE_JUMP_50K => return s.code_editor.scroll_to_line(50_000),
                    _ => {}
                }
            }
            s.code_editor.handle_event(event, now)
        }
        PrimitiveDemo::PasswordInput => s.password.handle_event(event, now),
        PrimitiveDemo::Editable => s.editable.handle_event(event, now),
        PrimitiveDemo::TagsInput => s.tags_input.handle_event(event, now),
        PrimitiveDemo::OtpInput => s.otp_input.handle_event(event),
        PrimitiveDemo::Sliders => {
            let mut e = s.slider.handle_event(event, s.slider_rect);
            e.extend(s.range_slider.handle_event(event, s.rslider_rect));
            e
        }
        PrimitiveDemo::NumberInput => s.number_input.handle_event(event),
        PrimitiveDemo::TimeField => s.time_field.handle_event(event),
        PrimitiveDemo::RatingGroup => s.rating.handle_event(event, s.rating_rect),
        PrimitiveDemo::Resizable => s.resizable.handle_event(event),
        PrimitiveDemo::ColorPicker => s.color_picker.handle_event(
            event,
            s.color_area_rect,
            s.color_hue_rect,
            s.color_alpha_rect,
        ),
        _ => Vec::new(),
    }
}
