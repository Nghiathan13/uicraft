use uicraft::prelude::*;
use uicraft_components::{
    password_input::{handle_password_input, password_input_part, password_reveal_button_part},
    tokens::GeistTokens,
};

pub const ENABLED_LABEL: &str = "Password";
pub const ENABLED_PLACEHOLDER: &str = "Enter password";
pub const ENABLED_INITIAL: &str = "hunter2!";
pub const DISABLED_LABEL: &str = "Locked token";
pub const DISABLED_PLACEHOLDER: &str = "No token";
pub const DISABLED_INITIAL: &str = "tok_live_99";

pub fn create_password_inputs(
    enabled_ids: [NodeId; 2],
    disabled_ids: [NodeId; 2],
    platform: PlatformProfile,
    blink_timer: TimerId,
) -> [PasswordInput; 2] {
    let [input_id, reveal_id] = enabled_ids;
    let [disabled_input_id, disabled_reveal_id] = disabled_ids;
    [
        PasswordInput::new(input_id, reveal_id, platform)
            .with_initial(ENABLED_INITIAL)
            .with_blink_timer(blink_timer, CaretBlink::DEFAULT_INTERVAL_MS),
        PasswordInput::new(disabled_input_id, disabled_reveal_id, platform)
            .with_initial(DISABLED_INITIAL)
            .with_disabled(true),
    ]
}

pub fn mount_password_inputs(
    tree: &mut UnstyledTree,
    password: &PasswordInput,
    disabled_password: &PasswordInput,
    label_ids: [NodeId; 2],
    area: Rect,
    tokens: &GeistTokens,
) {
    let [enabled_label_id, disabled_label_id] = label_ids;
    let ctrl_h = f64::from(tokens.ctrl_height);
    let line_h = f64::from(tokens.line_height);
    let label_gap = (f64::from(tokens.gap) * 0.5).max(4.0);
    let group_gap = f64::from(tokens.gap) * 2.0;
    let gap = f64::from(tokens.gap);
    let row_w = 320.0_f64.min(area.width);
    let reveal_w = ctrl_h.min(row_w);
    let input_w = (row_w - reveal_w - gap).max(0.0);
    let block_h = line_h + label_gap + ctrl_h;
    let total_h = block_h * 2.0 + group_gap;
    let start_x = area.x + ((area.width - row_w) * 0.5).max(0.0);
    let mut top = area.y + ((area.height - total_h) * 0.5).max(0.0);

    let input_layout = taffy::Style {
        size: taffy::Size {
            width: taffy::Dimension::length(input_w as f32),
            height: taffy::Dimension::length(ctrl_h as f32),
        },
        padding: taffy::Rect {
            left: taffy::LengthPercentage::length(tokens.pad_x),
            right: taffy::LengthPercentage::length(tokens.pad_x),
            top: taffy::LengthPercentage::length(tokens.pad_y),
            bottom: taffy::LengthPercentage::length(tokens.pad_y),
        },
        ..Default::default()
    };
    let reveal_layout = tokens.icon_control_layout();

    for (control, label, placeholder, label_id) in [
        (
            password,
            ENABLED_LABEL,
            ENABLED_PLACEHOLDER,
            enabled_label_id,
        ),
        (
            disabled_password,
            DISABLED_LABEL,
            DISABLED_PLACEHOLDER,
            disabled_label_id,
        ),
    ] {
        let disabled = control.is_disabled();
        let label_style = TextStyle {
            overflow: TextOverflow::Ellipsis,
            ..tokens.control_text(if disabled {
                tokens.fg_disabled
            } else {
                tokens.fg
            })
        };
        let label_rect = Rect {
            x: start_x,
            y: top,
            width: row_w,
            height: line_h,
        };
        tree.add_overlay(
            PartSpec::new(label_id)
                .z_index(1)
                .render_slot(move |cx, rect, _| cx.draw_text_left_cow(rect, label, label_style)),
            label_rect,
        );

        let input_rect = Rect {
            x: start_x,
            y: top + line_h + label_gap,
            width: input_w,
            height: ctrl_h,
        };
        let reveal_rect = Rect {
            x: start_x + input_w + gap,
            y: input_rect.y,
            width: reveal_w,
            height: ctrl_h,
        };
        tree.add_overlay(
            password_input_part(
                control,
                label,
                placeholder,
                false,
                input_layout.clone(),
                tokens,
            )
            .z_index(1),
            input_rect,
        );
        tree.add_overlay(
            password_reveal_button_part(control, reveal_layout.clone(), tokens).z_index(1),
            reveal_rect,
        );
        top += block_h + group_gap;
    }
}

// Forward input to PasswordInput primitives using the tree's prepared display text geometry.
pub fn handle_event(
    password: &mut PasswordInput,
    disabled_password: &mut PasswordInput,
    tree: &UnstyledTree,
    event: &InputEvent,
    now: Timestamp,
) -> Vec<Effect> {
    let mut effects = handle_password_input(password, tree, event, now);
    effects.extend(handle_password_input(disabled_password, tree, event, now));
    effects
}
