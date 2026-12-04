//! Project a read-only text selection onto ordered, independently laid out parts.
//!
//! Spec: W3C Selection API (`Range` anchor/focus across nodes) + VS Code multi-part copy

use std::ops::Range;

use crate::{Effect, NodeId, text_editing::clamp_char_boundary};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextSelection {
    anchor: NodeId,
    anchor_range: (usize, usize),
    focus: NodeId,
    focus_byte: usize,
}

pub struct SelectedTextPart<'a> {
    pub id: NodeId,
    pub range: Range<usize>,
    pub text: &'a str,
    pub separator: &'static str,
}

impl TextSelection {
    /// Byte indices refer to the original text of each part. The anchor can be
    /// a single character boundary or an already selected word or line.
    pub fn new(
        anchor: NodeId,
        anchor_range: (usize, usize),
        focus: NodeId,
        focus_byte: usize,
    ) -> Self {
        Self {
            anchor,
            anchor_range,
            focus,
            focus_byte,
        }
    }

    /// Return the selected ranges in reading order, including partial endpoints.
    pub fn parts<'a>(
        self,
        parts: impl Iterator<Item = (NodeId, &'a str, &'static str)> + Clone,
    ) -> impl Iterator<Item = SelectedTextPart<'a>> {
        let order = |id| parts.clone().position(|(part, _, _)| part == id);
        let endpoints = order(self.anchor)
            .zip(order(self.focus))
            .map(|(anchor, focus)| {
                let (anchor_start, anchor_end) = self.anchor_range;
                if anchor == focus {
                    (
                        (anchor, anchor_start.min(self.focus_byte)),
                        (focus, anchor_end.max(self.focus_byte)),
                    )
                } else if anchor < focus {
                    ((anchor, anchor_start), (focus, self.focus_byte))
                } else {
                    ((focus, self.focus_byte), (anchor, anchor_end))
                }
            });
        parts
            .enumerate()
            .filter_map(move |(index, (id, text, separator))| {
                let ((first, start), (last, end)) = endpoints?;
                if index < first || index > last {
                    return None;
                }
                let from = if index == first {
                    clamp_char_boundary(text, start)
                } else {
                    0
                };
                let to = if index == last {
                    clamp_char_boundary(text, end)
                } else {
                    text.len()
                };
                Some(SelectedTextPart {
                    id,
                    range: from.min(to)..to,
                    text,
                    separator: if index < last { separator } else { "" },
                })
            })
    }

    pub fn copy<'a>(
        self,
        parts: impl Iterator<Item = (NodeId, &'a str, &'static str)> + Clone,
    ) -> Vec<Effect> {
        let mut text = String::new();
        for part in self.parts(parts) {
            text.push_str(&part.text[part.range]);
            text.push_str(part.separator);
        }
        if text.is_empty() {
            Vec::new()
        } else {
            vec![Effect::CopyToClipboard(text)]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_partial_endpoints_in_document_order_in_both_directions() {
        let parts = [
            (NodeId(1), "GPU", "\t"),
            (NodeId(2), "Việt Nam", "\n"),
            (NodeId(3), "RAM", "\n"),
        ];
        for selection in [
            TextSelection::new(NodeId(1), (1, 1), NodeId(3), 2),
            TextSelection::new(NodeId(3), (2, 2), NodeId(1), 1),
        ] {
            let ranges: Vec<_> = selection
                .parts(parts.into_iter())
                .map(|part| (part.id, part.range))
                .collect();
            assert_eq!(
                ranges,
                [(NodeId(1), 1..3), (NodeId(2), 0..10), (NodeId(3), 0..2)]
            );
            assert_eq!(
                selection.copy(parts.into_iter()),
                [Effect::CopyToClipboard("PU\tViệt Nam\nRA".into())]
            );
        }
        let selection = TextSelection::new(NodeId(2), (3, 3), NodeId(3), 0);
        assert_eq!(
            selection.copy(parts.into_iter()),
            [Effect::CopyToClipboard("ệt Nam\n".into())]
        );
    }
}
