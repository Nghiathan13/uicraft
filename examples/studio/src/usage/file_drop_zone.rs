use std::path::{Path, PathBuf};

use uicraft::prelude::*;
use uicraft_components::{
    file_drop_zone::{file_drop_remove_part, file_drop_surface_part, file_drop_trigger_part},
    tokens::GeistTokens,
};

pub const LABEL: &str = "File attachments";
pub const CHOOSE: &str = "Choose files…";
const INSTRUCTIONS: &str = "Drop files into this window.";
const LIMITS: &str = "PNG, JPG, JSON, TOML · 2 MB each · Up to 4 files";
const EXTENSIONS: [&str; 4] = ["png", "jpg", "json", "toml"];

#[derive(Default)]
pub struct Feedback {
    rejections: Vec<String>,
    notice: Option<String>,
}

impl Feedback {
    pub fn reset(&mut self) {
        self.rejections.clear();
        self.notice = None;
    }

    pub fn set_notice(&mut self, notice: String) {
        self.reset();
        self.notice = Some(notice);
    }

    fn lines(&self, zone: &FileDropZone) -> Vec<String> {
        if let Some(notice) = &self.notice {
            return vec![notice.clone()];
        }
        let count = zone.accepted().len();
        let summary = if count == 1 {
            "1 file attached.".into()
        } else {
            format!("{count} files attached.")
        };
        std::iter::once(summary)
            .chain(self.rejections.iter().cloned())
            .collect()
    }
}

pub fn create_zone(zone: NodeId, choose: NodeId, file_id_base: u64) -> FileDropZone {
    FileDropZone::new(zone, choose, file_id_base)
        .with_accept_extensions(EXTENSIONS)
        .with_max_file_size(2_000_000)
        .with_max_files(4)
}

pub fn choose_paths(provider: &mut dyn DialogProvider) -> DialogResponse {
    provider.show_file_dialog(
        &FileDialogRequest::open_files()
            .with_title("Choose attachments")
            .with_filter(FileFilter::new("Supported files", &EXTENSIONS)),
    )
}

// OS drop and picker results share validation. Inspect metadata and keep only display names.
pub fn attach_paths(
    zone: &mut FileDropZone,
    feedback: &mut Feedback,
    paths: Vec<PathBuf>,
) -> Vec<Effect> {
    feedback.notice = None;
    let files = paths
        .into_iter()
        .filter_map(|path| {
            let name = display_name(&path);
            match std::fs::metadata(&path) {
                Ok(metadata) if metadata.is_file() => {
                    Some(DroppedFile::new(name, "", metadata.len()))
                }
                Ok(_) => {
                    feedback
                        .rejections
                        .push(format!("{name}: choose a regular file."));
                    None
                }
                Err(_) => {
                    feedback
                        .rejections
                        .push(format!("{name}: could not read file information."));
                    None
                }
            }
        })
        .collect();
    let effects = zone.drop_files(files);
    feedback
        .rejections
        .extend(zone.last_rejected().iter().map(|rejected| {
            let reason = match rejected.reason {
                FileRejectReason::Disabled => "attachments are disabled",
                FileRejectReason::InvalidType => "file type is not supported",
                FileRejectReason::TooLarge => "file exceeds 2 MB",
                FileRejectReason::TooManyFiles => "limit of 4 files reached",
            };
            format!("{}: {reason}.", rejected.file.name)
        }));
    effects
}

fn display_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(|| "Item".into(), |name| name.to_string_lossy().into_owned())
}

pub fn mount_preview(
    tree: &mut UnstyledTree,
    zone: &FileDropZone,
    feedback: &Feedback,
    [hint_id, status_id]: [NodeId; 2],
    area: Rect,
    tokens: &GeistTokens,
) {
    let width = area.width.min(420.0);
    let line = f64::from(tokens.line_height);
    let ctrl = f64::from(tokens.ctrl_height);
    let gap = f64::from(tokens.gap).min(4.0);
    let pad = f64::from(tokens.pad_x);
    let row_count = zone.accepted().len().div_ceil(2) as f64;
    let base_height = 2.0 * pad + 2.0 * line + (1.0 + row_count) * ctrl + (2.0 + row_count) * gap;
    let mut messages = feedback.lines(zone);
    let full_message = messages.join(" ");
    let visible_rows = ((area.height - base_height) / line.max(1.0))
        .floor()
        .max(1.0) as usize;
    if messages.len() > visible_rows {
        let omitted = messages.len() - visible_rows + 1;
        if visible_rows > 1 {
            messages.truncate(visible_rows - 1);
            messages.push(format!("{omitted} more attachment errors."));
        } else {
            // Leave room for the first actionable error when the preview is short.
            messages.drain(0..1);
            messages.truncate(1);
        }
    }
    let feedback_height = messages.len() as f64 * line;
    let height = base_height + feedback_height;
    let bounds = Rect {
        x: area.x + (area.width - width) * 0.5,
        y: area.y + ((area.height - height) * 0.5).max(0.0),
        width,
        height,
    };
    let id = zone.id();
    tree.add_overlay(
        file_drop_surface_part(zone, LABEL, tokens).z_index(1),
        bounds,
    );

    let inner = Rect {
        x: bounds.x + pad,
        y: bounds.y + pad,
        width: (width - 2.0 * pad).max(0.0),
        height: line,
    };
    let text = TextStyle {
        overflow: TextOverflow::Ellipsis,
        ..tokens.control_text(tokens.fg)
    };
    let muted = TextStyle {
        overflow: TextOverflow::Ellipsis,
        ..tokens.control_text(tokens.fg_muted)
    };
    tree.add_overlay_child(
        id,
        PartSpec::new(hint_id)
            .semantics(SemanticsNode::new(
                hint_id,
                Role::Label,
                format!("{INSTRUCTIONS} {LIMITS}"),
            ))
            .render_slot(move |cx, rect, _| {
                cx.draw_text_left_cow(
                    Rect {
                        height: line,
                        ..rect
                    },
                    INSTRUCTIONS,
                    text,
                );
                cx.draw_text_left_cow(
                    Rect {
                        y: rect.y + line,
                        height: line,
                        ..rect
                    },
                    LIMITS,
                    muted,
                );
            }),
        Rect {
            height: 2.0 * line,
            ..inner
        },
    );

    let picker = Rect {
        y: inner.y + 2.0 * line + gap,
        width: inner.width.min(112.0),
        height: ctrl,
        ..inner
    };
    let mut button = file_drop_trigger_part(
        zone,
        CHOOSE,
        tokens.control_layout(picker.width as f32),
        tokens,
    );
    if let Some(semantics) = &mut button.semantics {
        semantics.described_by.push(hint_id);
    }
    tree.add_overlay_child(id, button, picker);

    let list_y = picker.y + ctrl + gap;
    let item_width = ((inner.width - gap) * 0.5).max(0.0);
    for (index, file) in zone.accepted().iter().enumerate() {
        let rect = Rect {
            x: inner.x + (index % 2) as f64 * (item_width + gap),
            y: list_y + (index / 2) as f64 * (ctrl + gap),
            width: item_width,
            height: ctrl,
        };
        tree.add_overlay_child(
            id,
            file_drop_remove_part(zone, file, tokens.control_layout(item_width as f32), tokens),
            rect,
        );
    }

    tree.add_overlay_child(
        id,
        PartSpec::new(status_id)
            .semantics(
                SemanticsNode::new(status_id, Role::Status, full_message)
                    .with_live(LiveRegion::Polite)
                    .with_live_atomic(true),
            )
            .render_slot(move |cx, rect, _| {
                for (row, message) in messages.iter().enumerate() {
                    cx.draw_text_left(
                        Rect {
                            y: rect.y + row as f64 * line,
                            height: line,
                            ..rect
                        },
                        message,
                        muted,
                    );
                }
            }),
        Rect {
            y: list_y + row_count * (ctrl + gap),
            height: feedback_height,
            ..inner
        },
    );
}
