//! Primitive `FileDropZone` (Vùng kéo-thả & kiểm duyệt tập tin chuẩn Ark UI / Zag.js / React Aria):
//! - Quản lý trạng thái kéo vào (`is_drag_over`), danh sách tập tin hợp lệ và tập tin bị từ chối kèm lý do rõ ràng
//!   (`FileRejectReason::{Disabled, InvalidType, TooLarge, TooManyFiles}`).
//! - Click hoặc nhấn `Enter`/`Space` phát `Effect::Activated(trigger_id)` để tầng OS mở hộp thoại chọn file!
//!
//! Spec: Ark UI / React Aria DropZone

use std::borrow::Cow;

use uicraft_behaviors::{
    Effect, InputEvent, Key, NodeId, PointerButton, Rect, Role, SemanticAction, SemanticsNode,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DroppedFile {
    pub name: String,
    pub mime: String,
    pub size_bytes: u64,
}

impl DroppedFile {
    pub fn new(name: impl Into<String>, mime: impl Into<String>, size_bytes: u64) -> Self {
        Self {
            name: name.into(),
            mime: mime.into(),
            size_bytes,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileRejectReason {
    Disabled,
    InvalidType,
    TooLarge,
    TooManyFiles,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcceptedFile {
    pub remove_id: NodeId,
    pub file: DroppedFile,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RejectedFile {
    pub file: DroppedFile,
    pub reason: FileRejectReason,
}

#[derive(Debug, Clone)]
pub struct FileDropZone {
    zone_id: NodeId,
    trigger_id: NodeId,
    next_file_id: u64,
    accepted: Vec<AcceptedFile>,
    last_rejected: Vec<RejectedFile>,
    accept_extensions: Vec<String>,
    accept_mimes: Vec<String>,
    max_file_size_bytes: Option<u64>,
    max_files: Option<usize>,
    multiple: bool,
    drag_over: bool,
    focused: bool,
    disabled: bool,
}

impl FileDropZone {
    pub fn new(zone_id: NodeId, trigger_id: NodeId, file_id_base: u64) -> Self {
        Self {
            zone_id,
            trigger_id,
            next_file_id: file_id_base,
            accepted: Vec::new(),
            last_rejected: Vec::new(),
            accept_extensions: Vec::new(),
            accept_mimes: Vec::new(),
            max_file_size_bytes: None,
            max_files: None,
            multiple: true,
            drag_over: false,
            focused: false,
            disabled: false,
        }
    }

    pub fn with_accept_extensions<I, S>(mut self, exts: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.accept_extensions = exts
            .into_iter()
            .map(|e| e.into().trim_start_matches('.').to_ascii_lowercase())
            .collect();
        self
    }

    pub fn with_accept_mimes<I, S>(mut self, mimes: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.accept_mimes = mimes
            .into_iter()
            .map(|m| m.into().to_ascii_lowercase())
            .collect();
        self
    }

    pub const fn with_max_file_size(mut self, bytes: u64) -> Self {
        self.max_file_size_bytes = Some(bytes);
        self
    }

    pub const fn with_max_files(mut self, max: usize) -> Self {
        self.max_files = Some(max);
        self
    }

    pub const fn with_multiple(mut self, multiple: bool) -> Self {
        self.multiple = multiple;
        self
    }

    pub const fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn accepted(&self) -> &[AcceptedFile] {
        &self.accepted
    }

    pub fn last_rejected(&self) -> &[RejectedFile] {
        &self.last_rejected
    }

    pub const fn is_drag_over(&self) -> bool {
        self.drag_over
    }

    pub const fn is_focused(&self) -> bool {
        self.focused
    }

    pub fn set_drag_over(&mut self, over: bool) -> Vec<Effect> {
        let next = over && !self.disabled;
        if next != self.drag_over {
            self.drag_over = next;
            vec![Effect::RequestRedraw]
        } else {
            Vec::new()
        }
    }

    fn matches_type(&self, file: &DroppedFile) -> bool {
        if self.accept_extensions.is_empty() && self.accept_mimes.is_empty() {
            return true;
        }
        let ext_ok = file
            .name
            .rsplit_once('.')
            .map(|(_, ext)| ext.to_ascii_lowercase())
            .is_some_and(|ext| self.accept_extensions.iter().any(|a| a == &ext));
        let mime_lower = file.mime.to_ascii_lowercase();
        let mime_ok = self.accept_mimes.iter().any(|pat| {
            if let Some(prefix) = pat.strip_suffix("/*") {
                mime_lower.starts_with(&format!("{prefix}/"))
            } else {
                mime_lower == *pat
            }
        });
        ext_ok || mime_ok
    }

    /// Kiểm duyệt danh sách tập tin người dùng vừa thả hoặc chọn từ hộp thoại OS.
    pub fn drop_files(&mut self, files: Vec<DroppedFile>) -> Vec<Effect> {
        self.drag_over = false;
        self.last_rejected.clear();

        if self.disabled {
            self.last_rejected = files
                .into_iter()
                .map(|file| RejectedFile {
                    file,
                    reason: FileRejectReason::Disabled,
                })
                .collect();
            return vec![Effect::RequestRedraw];
        }

        if !self.multiple && !files.is_empty() {
            self.accepted.clear();
        }
        let limit = if !self.multiple {
            Some(1)
        } else {
            self.max_files
        };

        for file in files {
            if !self.matches_type(&file) {
                self.last_rejected.push(RejectedFile {
                    file,
                    reason: FileRejectReason::InvalidType,
                });
                continue;
            }
            if let Some(max_b) = self.max_file_size_bytes
                && file.size_bytes > max_b
            {
                self.last_rejected.push(RejectedFile {
                    file,
                    reason: FileRejectReason::TooLarge,
                });
                continue;
            }
            if let Some(max_n) = limit
                && self.accepted.len() >= max_n
            {
                self.last_rejected.push(RejectedFile {
                    file,
                    reason: FileRejectReason::TooManyFiles,
                });
                continue;
            }
            let remove_id = NodeId(self.next_file_id);
            self.next_file_id = self.next_file_id.saturating_add(1);
            self.accepted.push(AcceptedFile { remove_id, file });
        }

        vec![Effect::RequestRedraw]
    }

    pub fn remove_file(&mut self, index: usize) -> Vec<Effect> {
        if index < self.accepted.len() && !self.disabled {
            self.accepted.remove(index);
            vec![Effect::RequestRedraw]
        } else {
            Vec::new()
        }
    }

    pub fn clear(&mut self) -> Vec<Effect> {
        self.accepted.clear();
        self.last_rejected.clear();
        vec![Effect::RequestRedraw]
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        if self.disabled {
            return Vec::new();
        }
        match event {
            InputEvent::PointerDown { button, target, .. } if *button == PointerButton::Primary => {
                if let Some(tid) = *target {
                    if let Some(idx) = self.accepted.iter().position(|f| f.remove_id == tid) {
                        return self.remove_file(idx);
                    }
                    if tid == self.trigger_id || tid == self.zone_id {
                        self.focused = true;
                        return vec![
                            Effect::SetFocus(self.trigger_id),
                            Effect::Activated(self.trigger_id),
                            Effect::RequestRedraw,
                        ];
                    }
                }
                self.focused = false;
                Vec::new()
            }
            InputEvent::KeyDown { key, repeat, .. }
                if self.focused && matches!(key, Key::Enter | Key::Space) && !*repeat =>
            {
                vec![Effect::Activated(self.trigger_id), Effect::RequestRedraw]
            }
            InputEvent::SemanticAction { target, action } => {
                if let Some(idx) = self.accepted.iter().position(|f| f.remove_id == *target)
                    && matches!(action, SemanticAction::Click)
                {
                    return self.remove_file(idx);
                }
                if *target == self.trigger_id {
                    match action {
                        SemanticAction::Click => {
                            vec![Effect::Activated(self.trigger_id), Effect::RequestRedraw]
                        }
                        SemanticAction::Focus => {
                            self.focused = true;
                            vec![Effect::SetFocus(self.trigger_id), Effect::RequestRedraw]
                        }
                        _ => Vec::new(),
                    }
                } else {
                    Vec::new()
                }
            }
            _ => Vec::new(),
        }
    }

    /// Auto-Semantics chuẩn WAI-ARIA 1.2 (`Role::Region` + Trigger `Role::Button` + nút xóa từng file).
    pub fn semantics_nodes(
        &self,
        label: impl Into<Cow<'static, str>>,
        zone_bounds: Rect,
        trigger_bounds: Rect,
    ) -> Vec<SemanticsNode> {
        let mut children = Vec::with_capacity(self.accepted.len() + 1);
        children.push(self.trigger_id);
        for f in &self.accepted {
            children.push(f.remove_id);
        }

        let mut nodes = Vec::with_capacity(self.accepted.len() + 2);
        nodes.push(
            SemanticsNode::new(self.zone_id, Role::Region, label)
                .with_bounds(zone_bounds)
                .with_disabled(self.disabled)
                .with_children(children),
        );
        nodes.push(
            SemanticsNode::new(self.trigger_id, Role::Button, "Choose or Drop Files")
                .with_bounds(trigger_bounds)
                .with_disabled(self.disabled),
        );
        for f in &self.accepted {
            nodes.push(
                SemanticsNode::new(f.remove_id, Role::Button, format!("Remove {}", f.file.name))
                    .with_bounds(zone_bounds)
                    .with_disabled(self.disabled),
            );
        }
        nodes
    }
}
