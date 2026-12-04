//! Validation status helpers cho text field: bộ đếm ký tự + thông điệp lỗi.
//!
//! Tuân WCAG 2.2: 4.1.3 Status Messages (live region `polite`), 3.3.1 Error Identification
//! (`aria-invalid` + `aria-errormessage`), 3.3.3 Error Suggestion (thông điệp nêu cách sửa).
//!
//! Bộ đếm (`12/80`) là **paint-only** để screen reader không đọc mỗi lần gõ phím; chỉ khi còn
//! ≤ [`REMAINING_ANNOUNCE_THRESHOLD`] ký tự hoặc có lỗi mới mount `status_part` (live region).

use uicraft::prelude::*;

use super::tokens::GeistTokens;

/// Số ký tự còn lại bắt đầu được thông báo (tránh live region ồn mỗi keystroke).
pub const REMAINING_ANNOUNCE_THRESHOLD: usize = 10;

/// Thông điệp hiển thị/announce, có thể override để bản địa hoá.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationMessages {
    pub required: String,
    /// Mẫu có `{max}`.
    pub too_long: String,
    /// Mẫu có `{min}`.
    pub too_short: String,
    /// Mẫu có `{n}`.
    pub remaining: String,
}

impl Default for ValidationMessages {
    fn default() -> Self {
        Self {
            required: "Required".into(),
            too_long: "Maximum {max} characters".into(),
            too_short: "Minimum {min} characters".into(),
            remaining: "{n} characters remaining".into(),
        }
    }
}

fn fill(template: &str, key: &str, value: usize) -> String {
    template.replace(key, &value.to_string())
}

impl ValidationMessages {
    /// Thông điệp lỗi cho trạng thái **đã được công bố** (`validate()`).
    pub fn error(&self, field: &TextInput) -> Option<String> {
        match field.visible_validation() {
            ValidationState::Valid => None,
            ValidationState::ValueMissing => Some(self.required.clone()),
            ValidationState::TooLong => Some(fill(
                &self.too_long,
                "{max}",
                field.max_length().unwrap_or_default(),
            )),
            ValidationState::TooShort => Some(fill(
                &self.too_short,
                "{min}",
                field.min_length().unwrap_or_default(),
            )),
        }
    }

    pub fn remaining(&self, remaining: usize) -> String {
        fill(&self.remaining, "{n}", remaining)
    }
}

/// Nội dung bộ đếm `12/80`; `None` khi field không có `max_length`.
pub fn counter_text(field: &TextInput) -> Option<String> {
    let max = field.max_length()?;
    Some(format!("{}/{}", field.length(), max))
}

/// Văn bản status nên công bố: lỗi trước, sau đó là số ký tự còn lại khi gần chạm giới hạn.
pub fn status_text(field: &TextInput, messages: &ValidationMessages) -> Option<String> {
    if let Some(error) = messages.error(field) {
        return Some(error);
    }
    let remaining = field.max_length()?.saturating_sub(field.length());
    (remaining <= REMAINING_ANNOUNCE_THRESHOLD).then(|| messages.remaining(remaining))
}

fn status_style(color: (u8, u8, u8), tokens: &GeistTokens) -> TextStyle {
    TextStyle::new(tokens.font_size - 1.0, color)
        .line_height(tokens.line_height / tokens.font_size.max(1.0))
}

/// Bộ đếm `12/80` (paint-only, không semantics để không bị đọc mỗi keystroke).
pub fn counter_part(
    field: &TextInput,
    id: NodeId,
    tokens: &GeistTokens,
    layout: taffy::Style,
) -> Option<PartSpec> {
    let text = counter_text(field)?;
    let style = status_style(GeistTokens::rgb(tokens.fg_muted), tokens);
    Some(
        PartSpec::new(id)
            .layout(layout)
            .static_text(tokens.selectable_text(text, style, TextAlign::Right)),
    )
}

/// Thông điệp lỗi/còn lại dưới field — `Role::Status` + `aria-live=polite` + atomic.
///
/// Chỉ mount khi [`status_text`] trả `Some`; id này chính là `error_message` của field
/// (xem [`TextInput::with_error_message`]) nên `aria-errormessage` luôn trỏ tới node có thật.
pub fn status_part(
    field: &TextInput,
    id: NodeId,
    tokens: &GeistTokens,
    layout: taffy::Style,
    messages: &ValidationMessages,
) -> Option<PartSpec> {
    let text = status_text(field, messages)?;
    let color = if messages.error(field).is_some() {
        tokens.danger
    } else {
        tokens.fg_muted
    };
    let style = status_style(GeistTokens::rgb(color), tokens);
    let node = SemanticsNode::new(id, Role::Status, text.clone())
        .with_live(LiveRegion::Polite)
        .with_live_atomic(true);
    Some(
        PartSpec::new(id)
            .layout(layout)
            .semantics(node)
            .static_text(tokens.selectable_text(text, style, TextAlign::Left)),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_field(max: Option<usize>) -> TextInput {
        let mut field = TextInput::single_line(NodeId(60), "", PlatformProfile::WindowsLinux);
        if let Some(max) = max {
            field.set_max_length(Some(max));
        }
        field
    }

    #[test]
    fn counter_uses_the_configured_length_unit() {
        let mut field = make_field(Some(80));
        field.set_focused(true);
        field.handle_event(&InputEvent::ImeCommit("héllo".into()), Timestamp(1));
        assert_eq!(counter_text(&field).as_deref(), Some("5/80"));

        // Cùng nội dung nhưng đếm theo UTF-16 (web parity).
        field.set_length_unit(LengthUnit::CodeUnits);
        assert_eq!(counter_text(&field).as_deref(), Some("5/80"));
        field.handle_event(&InputEvent::ImeCommit("👨‍👩‍👧‍👦".into()), Timestamp(2));
        assert_eq!(counter_text(&field).as_deref(), Some("16/80"));

        assert_eq!(counter_text(&make_field(None)), None);
    }

    #[test]
    fn status_is_quiet_until_near_the_limit_or_invalid() {
        let messages = ValidationMessages::default();
        let mut field = make_field(Some(20)).with_required(true);
        field.set_focused(true);

        // Chưa validate + còn xa giới hạn -> không công bố gì.
        assert_eq!(status_text(&field, &messages), None);

        // validate() -> lỗi required được công bố.
        field.validate();
        assert_eq!(status_text(&field, &messages).as_deref(), Some("Required"));

        // Gõ tới còn <= 10 ký tự -> announce số còn lại.
        field.handle_event(&InputEvent::ImeCommit("0123456789".into()), Timestamp(1));
        assert_eq!(
            status_text(&field, &messages).as_deref(),
            Some("10 characters remaining")
        );

        // Còn nhiều hơn ngưỡng -> im lặng.
        field.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(60),
                action: SemanticAction::SetText("0123".into()),
            },
            Timestamp(2),
        );
        assert_eq!(status_text(&field, &messages), None);
    }

    #[test]
    fn messages_can_be_localised() {
        let messages = ValidationMessages {
            required: "Bắt buộc".into(),
            too_long: "Tối đa {max} ký tự".into(),
            too_short: "Tối thiểu {min} ký tự".into(),
            remaining: "Còn {n} ký tự".into(),
        };
        let mut field = make_field(Some(5)).with_required(true);
        field.validate();
        assert!(field.semantics_node("", Rect::default()).required);
        assert_eq!(messages.error(&field).as_deref(), Some("Bắt buộc"));
        assert_eq!(messages.remaining(3), "Còn 3 ký tự");
    }

    #[test]
    fn error_message_is_announced_only_when_invalid() {
        let mut field = make_field(Some(3))
            .with_required(true)
            .with_error_message(NodeId(61));
        field.validate();
        let node = field.semantics_node("Name", Rect::default());
        assert_eq!(node.error_message, Some(NodeId(61)));
        assert_eq!(node.invalid, None); // recipe set invalid, primitive chỉ giữ policy

        field.handle_event(
            &InputEvent::SemanticAction {
                target: NodeId(60),
                action: SemanticAction::SetText("abc".into()),
            },
            Timestamp(1),
        );
        field.set_focused(true);
        let node = field.semantics_node("Name", Rect::default());
        assert_eq!(
            node.error_message, None,
            "hết lỗi thì không còn aria-errormessage"
        );
    }

    #[test]
    fn parts_are_quiet_and_paint_only_where_needed() {
        let tokens = GeistTokens::geist_dark();
        let layout = taffy::Style::default();
        let mut field = make_field(Some(80));

        let counter = counter_part(&field, NodeId(62), &tokens, layout.clone()).unwrap();
        assert!(
            counter.semantics.is_none(),
            "bộ đếm không được là live region"
        );

        assert!(
            status_part(
                &field,
                NodeId(63),
                &tokens,
                layout.clone(),
                &ValidationMessages::default()
            )
            .is_none()
        );

        field.validate();
        field.set_required(true);
        let status = status_part(
            &field,
            NodeId(63),
            &tokens,
            layout,
            &ValidationMessages::default(),
        )
        .unwrap();
        let node = status.semantics.unwrap();
        assert_eq!(node.role, Role::Status);
        assert_eq!(node.live, LiveRegion::Polite);
        assert!(node.live_atomic);
        assert!(!status.interactive);
    }
}
