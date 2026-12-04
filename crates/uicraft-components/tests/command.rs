use uicraft::prelude::*;
use uicraft_components::{
    command::{
        command_input_style, command_item_style, command_surface_style, mount_command_palette,
    },
    tokens::GeistTokens,
};

const ID_PALETTE: NodeId = NodeId(10);
const ID_BACKDROP: NodeId = NodeId(11);
const ID_INPUT: NodeId = NodeId(12);
const ID_LISTBOX: NodeId = NodeId(13);

fn sample_palette() -> CommandPalette {
    let items = vec![
        CommandItem::new(NodeId(101), "Open File").with_group("File"),
        CommandItem::new(NodeId(102), "Deploy Production")
            .with_group("Release")
            .with_disabled(true),
        CommandItem::new(NodeId(103), "Save Workspace").with_group("File"),
        CommandItem::new(NodeId(104), "Toggle Sidebar").with_group("View"),
        CommandItem::new(NodeId(105), "Zoom In").with_group("View"),
        CommandItem::new(NodeId(106), "Switch Theme").with_group("Settings"),
        CommandItem::new(NodeId(107), "Keyboard Shortcuts").with_group("Settings"),
        CommandItem::new(NodeId(108), "Open Settings")
            .with_keywords(["preferences"])
            .with_group("Settings"),
    ];
    CommandPalette::new(
        ID_PALETTE,
        ID_BACKDROP,
        items,
        PlatformProfile::WindowsLinux,
        TimerId(1),
    )
    .with_input_id(ID_INPUT)
    .with_listbox_id(ID_LISTBOX)
}

fn color_from_rgb((r, g, b): (u8, u8, u8)) -> Color {
    Color::from_rgb8(r, g, b)
}

#[test]
fn command_palette_styles_meet_wcag_contrast_across_all_themes() {
    let light = StyleSheet::from_toml(include_str!("../themes/geist_light.toml")).unwrap();
    let dark = StyleSheet::from_toml(include_str!("../themes/geist_dark.toml")).unwrap();
    let themes = [
        ("Geist Light", GeistTokens::from_sheet(&light)),
        ("Geist Dark", GeistTokens::from_sheet(&dark)),
        ("Geist Dark fallback", GeistTokens::geist_dark()),
    ];

    for (theme, tokens) in themes {
        let surface = command_surface_style(&tokens).resolve(&PartState::new());
        let Some(Background::Solid(surface_bg)) = surface.background else {
            panic!("{theme} command surface must have a solid background");
        };
        let surface_fg = color_from_rgb(surface.text_color.expect("surface text color"));
        assert!(
            meets_wcag(surface_fg, surface_bg, WcagLevel::AaNormal),
            "{theme} surface fg contrast"
        );
        assert!(
            meets_wcag(tokens.fg_muted, surface_bg, WcagLevel::AaNormal),
            "{theme} surface muted contrast"
        );

        let input_resting = command_input_style(&tokens).resolve(&PartState::new());
        let input_bg = match input_resting.background {
            Some(Background::Solid(c)) if c.a > 0 => c,
            _ => surface_bg,
        };
        let input_fg = color_from_rgb(input_resting.text_color.expect("input text color"));
        assert!(
            meets_wcag(input_fg, input_bg, WcagLevel::AaNormal),
            "{theme} input fg contrast"
        );
        let input_focused = command_input_style(&tokens)
            .resolve(&PartState::new().with_flag(PartStateFlags::FOCUS_VISIBLE, true));
        let ring = input_focused.focus_ring_color.expect("input focus ring");
        assert!(
            meets_wcag(ring, surface_bg, WcagLevel::UiComponent),
            "{theme} input focus ring contrast"
        );

        let item_style = command_item_style(&tokens);
        for (state_name, flags) in [
            ("resting", PartStateFlags::NONE),
            ("highlighted", PartStateFlags::HIGHLIGHTED),
            ("hover", PartStateFlags::HOVER),
            ("pressed", PartStateFlags::PRESSED),
        ] {
            let resolved = item_style.resolve(&PartState::new().with_flag(flags, true));
            assert_eq!(
                resolved.radius,
                Some(tokens.radius_ctrl),
                "{theme} {state_name}"
            );
            assert_eq!(
                resolved.text_align,
                Some(TextAlign::Left),
                "{theme} {state_name}"
            );
            let bg = match resolved.background {
                Some(Background::Solid(c)) if c.a > 0 => c,
                _ => surface_bg,
            };
            let fg = color_from_rgb(resolved.text_color.expect("item text color"));
            assert!(
                meets_wcag(fg, bg, WcagLevel::AaNormal),
                "{theme} {state_name} item fg contrast"
            );
            assert!(
                meets_wcag(tokens.fg_muted, bg, WcagLevel::AaNormal),
                "{theme} {state_name} item group contrast"
            );
        }

        let hovered = item_style.resolve(&PartState::new().with_flag(PartStateFlags::HOVER, true));
        let highlighted = item_style.resolve(
            &PartState::new()
                .with_flag(PartStateFlags::HOVER, true)
                .with_flag(PartStateFlags::HIGHLIGHTED, true)
                .with_flag(PartStateFlags::FOCUS_VISIBLE, true),
        );
        assert_eq!(
            hovered.background,
            Some(Background::Solid(tokens.surface_hover))
        );
        assert_eq!(
            highlighted.background,
            Some(Background::Solid(tokens.surface_active))
        );
        assert_eq!(highlighted.focus_ring_width, Some(2.0));
        assert!(
            meets_wcag(tokens.ring, tokens.surface_active, WcagLevel::UiComponent),
            "{theme} highlighted item focus ring contrast"
        );

        let disabled =
            item_style.resolve(&PartState::new().with_flag(PartStateFlags::DISABLED, true));
        assert_eq!(
            disabled.text_color,
            Some(GeistTokens::rgb(tokens.fg_disabled)),
            "{theme} disabled text color"
        );
    }
}

#[test]
fn command_palette_mounts_valid_wai_aria_windowed_and_empty_states_and_clamps_viewport() {
    let tokens = GeistTokens::default();
    let mut palette = sample_palette();
    palette.open(Some(NodeId(1)));

    let mount_and_audit = |palette: &CommandPalette, viewport: Size| {
        let mut tree = UnstyledTree::default();
        tree.begin_frame(Default::default(), Some(ID_INPUT));
        mount_command_palette(
            &mut tree,
            palette,
            ID_LISTBOX,
            "Command palette",
            "Search commands",
            "Type a command or search...",
            viewport,
            &tokens,
        );
        tree.compute_layout(viewport);
        let semantics = tree.semantics_tree();
        assert!(
            audit_semantics_tree(&semantics).is_empty(),
            "ARIA violations: {:?}",
            audit_semantics_tree(&semantics)
        );
        (tree, semantics)
    };

    // 1. Open state: six windowed rows and keyboard focus stays with the input.
    let viewport = Size {
        width: 960.0,
        height: 640.0,
    };
    let (tree, semantics) = mount_and_audit(&palette, viewport);
    let dialog = semantics.find(ID_PALETTE).unwrap();
    assert_eq!(dialog.role, Role::Dialog);
    assert!(dialog.modal);
    assert_eq!(dialog.children, [ID_INPUT, ID_LISTBOX]);

    let combobox = semantics.find(ID_INPUT).unwrap();
    assert_eq!(combobox.role, Role::ComboBox);
    assert_eq!(combobox.expanded, Some(true));
    assert_eq!(combobox.controls, [ID_LISTBOX]);
    assert_eq!(combobox.active_descendant, None);
    assert_eq!(semantics.find(NodeId(101)).unwrap().selected, Some(true));
    assert_eq!(
        combobox.placeholder.as_deref(),
        Some("Type a command or search...")
    );

    let listbox = semantics.find(ID_LISTBOX).unwrap();
    assert_eq!(listbox.role, Role::Listbox);
    assert_eq!(listbox.orientation, Some(Orientation::Vertical));
    assert_eq!(listbox.set_size, Some(8));
    assert_eq!(listbox.children.len(), 6);
    assert!(semantics.find(NodeId(102)).unwrap().disabled);
    let disabled_bounds = tree.bounds_of(NodeId(102)).unwrap();
    let disabled_center = Point {
        x: disabled_bounds.x + disabled_bounds.width * 0.5,
        y: disabled_bounds.y + disabled_bounds.height * 0.5,
    };
    assert_ne!(tree.hit_test(disabled_center), Some(NodeId(102)));

    // 2. Navigate past item 6 (PageDown -> NodeId(108)) -> window shifts so active_descendant never dangles.
    palette.handle_event(
        &InputEvent::KeyDown {
            key: Key::PageDown,
            repeat: false,
            modifiers: Modifiers::default(),
        },
        Timestamp(10),
        None,
    );
    assert_eq!(palette.highlighted(), Some(NodeId(108)));
    let (_, windowed_sem) = mount_and_audit(&palette, viewport);
    let windowed_combo = windowed_sem.find(ID_INPUT).unwrap();
    let windowed_list = windowed_sem.find(ID_LISTBOX).unwrap();
    assert_eq!(windowed_combo.active_descendant, Some(NodeId(108)));
    assert!(windowed_list.children.contains(&NodeId(108)));
    let last = windowed_sem.find(NodeId(108)).unwrap();
    assert_eq!(last.selected, Some(true));
    assert_eq!(last.pos_in_set, Some(8));
    assert_eq!(last.set_size, Some(8));

    // 3. Filtered state ("pref" -> matches "Open Settings" via keyword "preferences").
    palette.set_query("pref");
    let (_, filtered_sem) = mount_and_audit(&palette, viewport);
    assert_eq!(filtered_sem.find(ID_LISTBOX).unwrap().set_size, Some(1));
    assert_eq!(
        filtered_sem.find(ID_INPUT).unwrap().text_value.as_deref(),
        Some("pref")
    );
    assert_eq!(filtered_sem.find(ID_INPUT).unwrap().active_descendant, None);
    assert_eq!(filtered_sem.find(NodeId(108)).unwrap().selected, Some(true));

    // 4. Empty state (0 matches -> empty Listbox, active_descendant == None, muted empty message painted).
    palette.set_query("zzzz");
    let (mut empty_tree, empty_sem) = mount_and_audit(&palette, viewport);
    let empty_listbox = empty_sem.find(ID_LISTBOX).unwrap();
    assert!(empty_listbox.children.is_empty());
    assert_eq!(empty_listbox.set_size, Some(0));
    assert_eq!(empty_sem.find(ID_INPUT).unwrap().active_descendant, None);
    let mut scene = Scene::new();
    empty_tree.paint(&mut PaintCx::new(viewport, &mut scene), None);
    assert!(scene.commands().iter().any(|cmd| {
        matches!(cmd, DrawCmd::DrawText { text, style, .. }
            if text.as_ref() == "No commands found" && style.rgb == GeistTokens::rgb(tokens.fg_muted))
    }));

    // 5. Narrow viewport clamping: fits cleanly inside margins with valid semantics.
    palette.set_query("");
    let narrow = Size {
        width: 220.0,
        height: 180.0,
    };
    let (narrow_tree, narrow_sem) = mount_and_audit(&palette, narrow);
    let panel = narrow_tree.bounds_of(ID_PALETTE).unwrap();
    let margin = 2.0 * f64::from(tokens.pad_x);
    assert!(panel.x >= margin);
    assert!(panel.x + panel.width <= narrow.width - margin);
    assert!(panel.y >= margin);
    assert!(panel.y + panel.height <= narrow.height - margin);
    assert!(
        narrow_sem
            .find(ID_LISTBOX)
            .unwrap()
            .children
            .contains(&palette.highlighted().unwrap())
    );
}
