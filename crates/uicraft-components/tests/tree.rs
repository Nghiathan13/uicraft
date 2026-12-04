use uicraft::{behaviors::TreeNodeData, prelude::*};
use uicraft_components::{
    tokens::GeistTokens,
    tree::{
        TreeRenderConfig, measure_tree_width, mount_tree, tree_checkbox_svg, tree_chevron_svg,
        tree_container_part, tree_container_style, tree_height, tree_row_part, tree_row_style,
    },
};

const ID_LABEL: NodeId = NodeId(9);
const ID_TREE: NodeId = NodeId(10);
const ID_CRATES: NodeId = NodeId(20);
const ID_BEHAVIORS: NodeId = NodeId(21);
const ID_BEHAVIORS_TREE: NodeId = NodeId(22);
const ID_BEHAVIORS_FOCUS: NodeId = NodeId(23);
const ID_PRIMITIVES: NodeId = NodeId(24);
const ID_PRIMITIVES_DATA: NodeId = NodeId(25);
const ID_EXAMPLES: NodeId = NodeId(26);
const ID_EXAMPLES_MAIN: NodeId = NodeId(27);
const ID_LOCKED: NodeId = NodeId(28);

const TOGGLE_OFFSET: u64 = 1000;
const CHECKBOX_OFFSET: u64 = 2000;

fn toggle_id(id: NodeId) -> Option<NodeId> {
    (20..=28)
        .contains(&id.0)
        .then_some(NodeId(id.0 + TOGGLE_OFFSET))
}

fn checkbox_id(id: NodeId) -> Option<NodeId> {
    (20..=28)
        .contains(&id.0)
        .then_some(NodeId(id.0 + CHECKBOX_OFFSET))
}

fn toggle_owner(target: NodeId) -> Option<NodeId> {
    let raw = target.0.checked_sub(TOGGLE_OFFSET)?;
    (20..=28).contains(&raw).then_some(NodeId(raw))
}

fn checkbox_owner(target: NodeId) -> Option<NodeId> {
    let raw = target.0.checked_sub(CHECKBOX_OFFSET)?;
    (20..=28).contains(&raw).then_some(NodeId(raw))
}

fn color_from_rgb((r, g, b): (u8, u8, u8)) -> Color {
    Color::from_rgb8(r, g, b)
}

fn sample_tree(checkable: bool) -> Tree {
    Tree::new(
        vec![
            TreeNodeData {
                id: ID_CRATES,
                label: "crates".into(),
                parent: None,
                disabled: false,
            },
            TreeNodeData {
                id: ID_BEHAVIORS,
                label: "uicraft-behaviors".into(),
                parent: Some(ID_CRATES),
                disabled: false,
            },
            TreeNodeData {
                id: ID_BEHAVIORS_TREE,
                label: "tree.rs".into(),
                parent: Some(ID_BEHAVIORS),
                disabled: false,
            },
            TreeNodeData {
                id: ID_BEHAVIORS_FOCUS,
                label: "focus.rs".into(),
                parent: Some(ID_BEHAVIORS),
                disabled: false,
            },
            TreeNodeData {
                id: ID_PRIMITIVES,
                label: "uicraft-primitives".into(),
                parent: Some(ID_CRATES),
                disabled: false,
            },
            TreeNodeData {
                id: ID_PRIMITIVES_DATA,
                label: "data_grid.rs".into(),
                parent: Some(ID_PRIMITIVES),
                disabled: false,
            },
            TreeNodeData {
                id: ID_EXAMPLES,
                label: "examples".into(),
                parent: None,
                disabled: false,
            },
            TreeNodeData {
                id: ID_EXAMPLES_MAIN,
                label: "studio/main.rs".into(),
                parent: Some(ID_EXAMPLES),
                disabled: false,
            },
            TreeNodeData {
                id: ID_LOCKED,
                label: "Cargo.lock (locked)".into(),
                parent: None,
                disabled: true,
            },
        ],
        [ID_CRATES],
        checkable,
        TimerId(1),
    )
}

struct TreeHarnessApp {
    tree_model: Tree,
    ui_tree: UnstyledTree,
    tokens: GeistTokens,
    bounds: Rect,
    focused: Option<NodeId>,
    hovered: Option<NodeId>,
    last_activated: Option<NodeId>,
}

impl TreeHarnessApp {
    fn new(checkable: bool) -> Self {
        let tokens = GeistTokens::default();
        let tree_model = sample_tree(checkable);
        let mut engine = TextEngine::new();
        let width = measure_tree_width(&tree_model, &tokens, &mut engine, 1.0);
        let height = tree_height(&tree_model, &tokens);
        Self {
            tree_model,
            ui_tree: UnstyledTree::default(),
            tokens,
            bounds: Rect {
                x: 24.0,
                y: 48.0,
                width,
                height,
            },
            focused: None,
            hovered: None,
            last_activated: None,
        }
    }

    fn sync_focus(&mut self, target: Option<NodeId>) {
        self.focused = target;
        self.tree_model.sync_focus(target);
        self.ui_tree.set_focused(target);
    }
}

impl App for TreeHarnessApp {
    fn layout(&mut self, viewport: Size) {
        self.bounds.height = tree_height(&self.tree_model, &self.tokens);
        self.ui_tree.begin_frame(Default::default(), self.focused);
        self.ui_tree.add_overlay(
            PartSpec::new(ID_LABEL)
                .z_index(1)
                .semantics(SemanticsNode::new(ID_LABEL, Role::Label, "Workspace")),
            Rect {
                x: self.bounds.x,
                y: 20.0,
                width: self.bounds.width,
                height: f64::from(self.tokens.line_height),
            },
        );
        let config = TreeRenderConfig::new("Workspace")
            .with_labelled_by(Some(ID_LABEL))
            .with_focused_node(self.focused)
            .with_hovered_node(self.hovered)
            .with_toggle_id_for(toggle_id)
            .with_checkbox_id_for(checkbox_id);
        mount_tree(
            &mut self.ui_tree,
            &self.tree_model,
            ID_TREE,
            self.bounds,
            &config,
            &self.tokens,
        );
        self.ui_tree.compute_layout(viewport);
    }

    fn hit_test(&self, point: Point) -> Option<NodeId> {
        self.ui_tree.hit_test(point)
    }

    fn cursor_for(&self, hovered: Option<NodeId>, _captured: bool) -> CursorIcon {
        self.ui_tree.cursor_for(hovered)
    }

    fn on_event(&mut self, event: InputEvent, cx: &mut RuntimeCx) {
        self.hovered = cx.hovered();
        cx.apply_effects(&self.ui_tree.on_input_event(&event));
        if let InputEvent::KeyDown {
            key: Key::Tab,
            modifiers,
            ..
        } = &event
            && !modifiers.ctrl
            && !modifiers.alt
            && !modifiers.meta
        {
            let next = if self.focused.is_some_and(|id| self.tree_model.contains(id)) {
                None
            } else {
                self.tree_model.focus_stop()
            };
            self.sync_focus(next);
            cx.request_redraw();
            return;
        }

        let effects =
            self.tree_model
                .handle_event_with_parts(&event, cx.now(), checkbox_owner, toggle_owner);
        cx.apply_effects(&effects);
        for eff in &effects {
            match eff {
                Effect::SetFocus(id) => self.sync_focus(Some(*id)),
                Effect::ClearFocus => self.sync_focus(None),
                Effect::Activated(id) => self.last_activated = Some(*id),
                _ => {}
            }
        }
    }

    fn paint(&mut self, cx: &mut PaintCx<'_>) {
        self.ui_tree.paint(cx, self.hovered);
    }

    fn semantics(&self) -> Option<SemanticsTree> {
        Some(self.ui_tree.semantics_tree())
    }
}

#[test]
fn tree_styles_and_icons_meet_wcag_aa_contrast_across_all_themes_and_honor_overrides() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    assert!(SvgIcon::parse(tree_chevron_svg(false)).is_ok());
    assert!(SvgIcon::parse(tree_chevron_svg(true)).is_ok());
    assert!(tree_checkbox_svg(CheckedState::Unchecked).is_none());
    assert!(SvgIcon::parse(tree_checkbox_svg(CheckedState::Checked).unwrap()).is_ok());
    assert!(SvgIcon::parse(tree_checkbox_svg(CheckedState::Indeterminate).unwrap()).is_ok());

    for (theme, tokens) in themes {
        let container = tree_container_style(&tokens).resolve(&PartState::new());
        assert_eq!(container.radius, Some(tokens.radius_ctrl));
        let Some(Background::Solid(container_bg)) = container.background else {
            panic!("{theme} tree container must have a solid background");
        };
        assert_eq!(container.border_color, Some(tokens.border));
        assert_eq!(container.border_width, Some(1.0));

        let row_style = tree_row_style(&tokens);
        for (state, flags) in [
            ("resting", PartStateFlags::NONE),
            ("hover", PartStateFlags::HOVER),
            ("focused", PartStateFlags::FOCUSED),
            ("pressed", PartStateFlags::PRESSED),
            ("selected", PartStateFlags::SELECTED),
            (
                "selected+hover",
                PartStateFlags::SELECTED | PartStateFlags::HOVER,
            ),
            (
                "focused+focus-visible",
                PartStateFlags::FOCUSED | PartStateFlags::FOCUS_VISIBLE,
            ),
            (
                "selected+focus-visible",
                PartStateFlags::SELECTED | PartStateFlags::FOCUSED | PartStateFlags::FOCUS_VISIBLE,
            ),
        ] {
            let resolved = row_style.resolve(&PartState::new().with_flag(flags, true));
            assert_eq!(resolved.text_align, Some(TextAlign::Left));
            assert_eq!(resolved.radius, Some(tokens.radius_ctrl));
            let bg = match resolved.background {
                Some(Background::Solid(c)) if c.a > 0 => c,
                _ => container_bg,
            };
            let fg = color_from_rgb(resolved.text_color.expect("row text color"));
            assert!(
                meets_wcag(fg, bg, WcagLevel::AaNormal),
                "{theme} tree row {state} fg vs bg ({:.2}:1)",
                contrast_ratio(fg, bg)
            );
            assert!(
                meets_wcag(tokens.fg_muted, bg, WcagLevel::UiComponent),
                "{theme} tree chevron/unchecked checkbox vs bg ({:.2}:1)",
                contrast_ratio(tokens.fg_muted, bg)
            );
            assert!(
                meets_wcag(tokens.primary_bg, bg, WcagLevel::UiComponent),
                "{theme} tree checked box vs bg ({:.2}:1)",
                contrast_ratio(tokens.primary_bg, bg)
            );
            assert!(
                meets_wcag(tokens.primary_fg, tokens.primary_bg, WcagLevel::AaNormal),
                "{theme} tree checkmark vs fill ({:.2}:1)",
                contrast_ratio(tokens.primary_fg, tokens.primary_bg)
            );
            if flags.contains(PartStateFlags::FOCUS_VISIBLE) {
                let ring = resolved.focus_ring_color.expect("row focus ring");
                assert_eq!(resolved.focus_ring_width, Some(2.0));
                assert_eq!(resolved.focus_ring_offset, Some(-1.0));
                for (bg_name, ring_bg) in [
                    ("row_bg", bg),
                    ("container_bg", container_bg),
                    ("canvas", tokens.canvas),
                ] {
                    assert!(
                        meets_wcag(ring, ring_bg, WcagLevel::UiComponent),
                        "{theme} tree row focus ring vs {bg_name} ({:.2}:1)",
                        contrast_ratio(ring, ring_bg)
                    );
                }
            }
        }

        let disabled = row_style.resolve(&PartState::new().with_flag(
            PartStateFlags::DISABLED | PartStateFlags::FOCUS_VISIBLE,
            true,
        ));
        assert_eq!(
            disabled.background,
            Some(Background::Solid(Color::TRANSPARENT))
        );
        assert_eq!(
            disabled.text_color,
            Some(GeistTokens::rgb(tokens.fg_disabled))
        );
        assert_eq!(disabled.focus_ring_width, Some(0.0));
    }

    let custom_sheet = StyleSheet::from_toml(
        r##"
        [parts.tree.base]
        bg = "#141418"
        border_width = 1
        border_color = "#737373"
        radius = 6

        [parts.tree_row.base]
        bg = "#00000000"
        text_color = "#fafafa"
        text_align = "left"
        "##,
    )
    .unwrap();
    let custom_tokens = GeistTokens::from_sheet(&custom_sheet);
    let custom_container = tree_container_style(&custom_tokens).resolve(&PartState::new());
    assert_eq!(
        custom_container.background,
        Some(Background::Solid(Color::from_rgb8(0x14, 0x14, 0x18)))
    );
    assert_eq!(custom_container.radius, Some(6.0));
    let custom_row = tree_row_style(&custom_tokens).resolve(&PartState::new());
    assert_eq!(custom_row.text_color, Some((0xfa, 0xfa, 0xfa)));
}

#[test]
fn mount_tree_supports_checkable_and_plain_modes_apg_keyboard_pointer_and_passes_aria_audit() {
    let vp = Size {
        width: 720.0,
        height: 480.0,
    };

    for checkable in [false, true] {
        let mut harness = TestHarness::new(TreeHarnessApp::new(checkable), vp);

        let sem = harness.semantics().unwrap();
        assert!(audit_semantics_tree(&sem).is_empty());
        let tree_node = sem.find(ID_TREE).unwrap();
        assert_eq!(tree_node.role, Role::Tree);
        assert_eq!(tree_node.labelled_by, [ID_LABEL]);
        assert_eq!(tree_node.orientation, Some(Orientation::Vertical));
        assert_eq!(
            tree_node.children,
            vec![
                ID_CRATES,
                ID_BEHAVIORS,
                ID_PRIMITIVES,
                ID_EXAMPLES,
                ID_LOCKED
            ]
        );

        let crates_sem = sem.find(ID_CRATES).unwrap();
        assert_eq!(crates_sem.role, Role::TreeItem);
        assert_eq!(crates_sem.level, Some(1));
        assert_eq!(crates_sem.pos_in_set, Some(1));
        assert_eq!(crates_sem.set_size, Some(3));
        assert_eq!(crates_sem.expanded, Some(true));
        assert_eq!(
            crates_sem.checked,
            checkable.then_some(CheckedState::Unchecked)
        );

        let behaviors_sem = sem.find(ID_BEHAVIORS).unwrap();
        assert_eq!(behaviors_sem.level, Some(2));
        assert_eq!(behaviors_sem.pos_in_set, Some(1));
        assert_eq!(behaviors_sem.set_size, Some(2));
        assert_eq!(behaviors_sem.expanded, Some(false));
        assert_eq!(
            behaviors_sem.checked,
            checkable.then_some(CheckedState::Unchecked)
        );

        let locked_sem = sem.find(ID_LOCKED).unwrap();
        assert!(locked_sem.disabled);
        assert_eq!(locked_sem.level, Some(1));
        assert_eq!(locked_sem.pos_in_set, Some(3));
        assert_eq!(locked_sem.set_size, Some(3));
        assert_eq!(locked_sem.expanded, None);
        assert_eq!(
            locked_sem.checked,
            checkable.then_some(CheckedState::Unchecked)
        );

        assert_eq!(
            harness.app().cursor_for(Some(ID_CRATES), false),
            CursorIcon::Pointer
        );
        assert_eq!(
            harness.app().cursor_for(Some(ID_LOCKED), false),
            CursorIcon::NotAllowed
        );

        let scene = harness.paint_window_scene(WindowId::PRIMARY).unwrap();
        assert!(
            !scene.commands().iter().any(|cmd| {
                matches!(cmd, DrawCmd::DrawText { text, .. }
                    if text.contains('▸') || text.contains('▾') || text.contains('✓'))
            }),
            "must paint vector SVGs instead of raw ASCII glyphs"
        );
        assert!(
            scene
                .commands()
                .iter()
                .any(|cmd| matches!(cmd, DrawCmd::DrawSvg { .. }))
        );

        // Keyboard APG flow: Tab -> End (skips disabled ID_LOCKED -> lands on ID_EXAMPLES) -> Home -> ArrowDown -> ArrowRight -> Space -> Enter -> '*' -> typeahead.
        harness.press_key(Key::Tab);
        assert_eq!(harness.semantics().unwrap().focused, Some(ID_CRATES));

        let focus_scene = harness.paint_window_scene(WindowId::PRIMARY).unwrap();
        let ring = harness.app().tokens.ring;
        assert!(focus_scene.commands().iter().any(|cmd| {
            matches!(cmd, DrawCmd::StrokeRoundedRect { width, color, .. } if *width == 2.0 && *color == ring)
        }));

        harness.press_key(Key::End);
        assert_eq!(harness.semantics().unwrap().focused, Some(ID_EXAMPLES));
        harness.press_key(Key::Home);
        assert_eq!(harness.semantics().unwrap().focused, Some(ID_CRATES));

        harness.press_key(Key::ArrowDown);
        assert_eq!(harness.semantics().unwrap().focused, Some(ID_BEHAVIORS));
        harness.press_key(Key::ArrowRight);
        assert!(harness.app().tree_model.is_expanded(ID_BEHAVIORS));
        assert_eq!(harness.semantics().unwrap().focused, Some(ID_BEHAVIORS));
        harness.press_key(Key::ArrowRight);
        assert_eq!(
            harness.semantics().unwrap().focused,
            Some(ID_BEHAVIORS_TREE)
        );

        let leaf_sem = harness
            .semantics()
            .unwrap()
            .find(ID_BEHAVIORS_TREE)
            .unwrap()
            .clone();
        assert_eq!(leaf_sem.level, Some(3));
        assert_eq!(leaf_sem.pos_in_set, Some(1));
        assert_eq!(leaf_sem.set_size, Some(2));
        assert_eq!(leaf_sem.expanded, None);

        // Space checks leaf in checkable mode (cascading Indeterminate to parent/root) or selects in plain mode.
        harness.press_key(Key::Space);
        if checkable {
            assert_eq!(
                harness.app().tree_model.checked_state(ID_BEHAVIORS_TREE),
                CheckedState::Checked
            );
            assert_eq!(
                harness.app().tree_model.checked_state(ID_BEHAVIORS),
                CheckedState::Indeterminate
            );
            assert_eq!(
                harness.app().tree_model.checked_state(ID_CRATES),
                CheckedState::Indeterminate
            );
            let checked_sem = harness.semantics().unwrap();
            assert_eq!(
                checked_sem.find(ID_BEHAVIORS).unwrap().checked,
                Some(CheckedState::Indeterminate)
            );
            assert_eq!(
                checked_sem.find(ID_BEHAVIORS_TREE).unwrap().checked,
                Some(CheckedState::Checked)
            );

            // Space on focus.rs completes uicraft-behaviors to Checked.
            harness.press_key(Key::ArrowDown);
            harness.press_key(Key::Space);
            assert_eq!(
                harness.app().tree_model.checked_state(ID_BEHAVIORS),
                CheckedState::Checked
            );
            assert_eq!(
                harness.app().tree_model.checked_state(ID_CRATES),
                CheckedState::Indeterminate
            );
            harness.press_key(Key::ArrowUp);
        } else {
            assert_eq!(
                harness.app().tree_model.selected_id(),
                Some(ID_BEHAVIORS_TREE)
            );
        }

        // Enter selects & activates current row.
        harness.press_key(Key::Enter);
        assert_eq!(
            harness.app().tree_model.selected_id(),
            Some(ID_BEHAVIORS_TREE)
        );
        assert_eq!(harness.app().last_activated, Some(ID_BEHAVIORS_TREE));

        // ArrowLeft from leaf jumps to parent ID_BEHAVIORS, then ArrowLeft collapses it.
        harness.press_key(Key::ArrowLeft);
        assert_eq!(harness.semantics().unwrap().focused, Some(ID_BEHAVIORS));
        harness.press_key(Key::ArrowLeft);
        assert!(!harness.app().tree_model.is_expanded(ID_BEHAVIORS));

        // '*' expands all closed enabled siblings (ID_BEHAVIORS & ID_PRIMITIVES) without moving focus.
        harness.press_key_with(
            Key::Character("*".into()),
            Modifiers {
                shift: true,
                ..Default::default()
            },
        );
        assert_eq!(harness.semantics().unwrap().focused, Some(ID_BEHAVIORS));
        assert!(harness.app().tree_model.is_expanded(ID_BEHAVIORS));
        assert!(harness.app().tree_model.is_expanded(ID_PRIMITIVES));
        assert_eq!(harness.app().tree_model.typeahead_query(), "");
        assert!(audit_semantics_tree(&harness.semantics().unwrap()).is_empty());

        // Typeahead "da" jumps straight to data_grid.rs.
        harness.type_text("da");
        assert_eq!(
            harness.semantics().unwrap().focused,
            Some(ID_PRIMITIVES_DATA)
        );
        harness.advance_time(500);
        assert_eq!(harness.app().tree_model.typeahead_query(), "");

        // Pointer clicks on dedicated toggle chevron & checkbox targets.
        let toggle_primitives = harness
            .app()
            .ui_tree
            .bounds_of(toggle_id(ID_PRIMITIVES).unwrap())
            .unwrap();
        harness.click_at(Point {
            x: toggle_primitives.x + toggle_primitives.width * 0.5,
            y: toggle_primitives.y + toggle_primitives.height * 0.5,
        });
        assert!(!harness.app().tree_model.is_expanded(ID_PRIMITIVES));
        assert_eq!(harness.semantics().unwrap().focused, Some(ID_PRIMITIVES));

        if checkable {
            let cb_crates = harness
                .app()
                .ui_tree
                .bounds_of(checkbox_id(ID_CRATES).unwrap())
                .unwrap();
            harness.click_at(Point {
                x: cb_crates.x + cb_crates.width * 0.5,
                y: cb_crates.y + cb_crates.height * 0.5,
            });
            // Clicking checkbox on crates checks all enabled descendants WITHOUT collapsing crates!
            assert!(harness.app().tree_model.is_expanded(ID_CRATES));
            assert_eq!(
                harness.app().tree_model.checked_state(ID_CRATES),
                CheckedState::Checked
            );
            assert_eq!(
                harness.app().tree_model.checked_state(ID_PRIMITIVES_DATA),
                CheckedState::Checked
            );
        }

        // Disabled item ignores click.
        let locked_bounds = harness.semantics().unwrap().find(ID_LOCKED).unwrap().bounds;
        harness.click_at(Point {
            x: locked_bounds.x + 24.0,
            y: locked_bounds.y + locked_bounds.height * 0.5,
        });
        assert_ne!(harness.semantics().unwrap().focused, Some(ID_LOCKED));
        assert!(audit_semantics_tree(&harness.semantics().unwrap()).is_empty());
    }
}

#[test]
fn measure_tree_width_fits_all_labels_without_clipping_at_fractional_scales_and_keeps_legacy_part()
{
    let tokens = GeistTokens::default();
    let mut engine = TextEngine::new();
    let mut tree_model = sample_tree(true);
    tree_model.expand(ID_BEHAVIORS);
    tree_model.expand(ID_PRIMITIVES);
    tree_model.expand(ID_EXAMPLES);
    let viewport = Size {
        width: 720.0,
        height: 480.0,
    };
    let height = tree_height(&tree_model, &tokens);

    for scale in [1.0, 1.25, 1.5, 2.0] {
        let width = measure_tree_width(&tree_model, &tokens, &mut engine, scale);
        for x in [10.0, 10.25, 10.5, 10.75] {
            let mut ui_tree = UnstyledTree::default();
            ui_tree.begin_frame(Default::default(), tree_model.focus_stop());
            mount_tree(
                &mut ui_tree,
                &tree_model,
                ID_TREE,
                Rect {
                    x,
                    y: 16.0,
                    width,
                    height,
                },
                &TreeRenderConfig::new("Workspace"),
                &tokens,
            );
            ui_tree.compute_layout(viewport);
            assert!(audit_semantics_tree(&ui_tree.semantics_tree()).is_empty());

            let mut scene = Scene::new();
            ui_tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
            for row in tree_model.visible_rows() {
                let (rect, text, style, align) = scene
                    .commands()
                    .iter()
                    .find_map(|cmd| match cmd {
                        DrawCmd::DrawText {
                            rect,
                            text,
                            style,
                            align,
                        } if text.as_ref() == row.label => {
                            Some((*rect, text.as_ref(), *style, *align))
                        }
                        _ => None,
                    })
                    .expect("tree row label draw command");
                let lines = engine.line_metrics(rect, text, style, align, scale);
                assert_eq!(lines.len(), 1, "scale {scale} x={x} label={text}");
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
                    "clipped at scale={scale}, x={x}, label={text}"
                );
            }
        }
    }

    // Legacy tree_container_part + tree_row_part remain compatible and pass WAI-ARIA audit.
    let mut legacy_tree = UnstyledTree::default();
    legacy_tree.begin_frame(Default::default(), Some(ID_CRATES));
    legacy_tree.add_overlay(
        tree_container_part(&tree_model, ID_TREE, "Workspace", &tokens),
        Rect {
            x: 0.0,
            y: 0.0,
            width: 280.0,
            height: tree_height(&tree_model, &tokens),
        },
    );
    for (idx, row) in tree_model.visible_rows().iter().enumerate() {
        legacy_tree.add_overlay_child(
            ID_TREE,
            tree_row_part(
                &tree_model,
                row.id,
                &row.label,
                row.depth,
                row.has_children,
                tokens.control_layout(272.0),
                &tokens,
            ),
            Rect {
                x: 4.0,
                y: 4.0 + idx as f64 * 32.0,
                width: 272.0,
                height: 32.0,
            },
        );
    }
    legacy_tree.compute_layout(viewport);
    let legacy_sem = legacy_tree.semantics_tree();
    assert!(audit_semantics_tree(&legacy_sem).is_empty());
    assert_eq!(legacy_sem.find(ID_CRATES).unwrap().expanded, Some(true));
    assert_eq!(legacy_sem.find(ID_LOCKED).unwrap().expanded, None);
    assert!(legacy_sem.find(ID_LOCKED).unwrap().disabled);
}
