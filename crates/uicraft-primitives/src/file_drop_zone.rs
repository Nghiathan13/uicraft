//! Primitive `FileDropZone` (Vùng kéo-thả & kiểm duyệt tập tin chuẩn Ark UI / Zag.js / React Aria):
//! - Quản lý trạng thái kéo vào (`is_drag_over`), danh sách tập tin hợp lệ và tập tin bị từ chối kèm lý do rõ ràng
//!   (`FileRejectReason::{Disabled, InvalidType, TooLarge, TooManyFiles}`).
//! - Click hoặc nhấn `Enter`/`Space` phát `Effect::Activated(trigger_id)` để tầng OS mở hộp thoại chọn file!
//!
//! Spec: Ark UI / React Aria DropZone

use std::borrow::Cow;

use uicraft_behaviors::{
    Effect, InputEvent, Key, NodeId, PointerButton, PressBehavior, Rect, Role, SemanticAction,
    SemanticsNode,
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
    focused: Option<NodeId>,
    press: PressBehavior,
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
            focused: None,
            press: PressBehavior::new(),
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
        if disabled {
            self.drag_over = false;
            self.focused = None;
            self.press = PressBehavior::new();
        }
        self
    }

    pub const fn id(&self) -> NodeId {
        self.zone_id
    }

    pub const fn trigger_id(&self) -> NodeId {
        self.trigger_id
    }

    pub const fn is_disabled(&self) -> bool {
        self.disabled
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
        self.focused.is_some()
    }

    pub const fn focused(&self) -> Option<NodeId> {
        self.focused
    }

    pub fn pressed(&self) -> Option<NodeId> {
        self.press.pressed()
    }

    pub fn contains(&self, id: NodeId) -> bool {
        self.zone_id == id || self.trigger_id == id || self.remove_index(id).is_some()
    }

    pub fn tab_order(&self) -> impl Iterator<Item = NodeId> + '_ {
        std::iter::once(self.trigger_id)
            .chain(self.accepted.iter().map(|file| file.remove_id))
            .filter(|_| !self.disabled)
    }

    fn remove_index(&self, id: NodeId) -> Option<usize> {
        self.accepted.iter().position(|file| file.remove_id == id)
    }

    fn control_target(&self, id: NodeId) -> Option<NodeId> {
        if id == self.zone_id || id == self.trigger_id {
            Some(self.trigger_id)
        } else {
            self.remove_index(id).map(|_| id)
        }
    }

    pub fn set_focused(&mut self, target: Option<NodeId>) -> Vec<Effect> {
        let target = target
            .filter(|_| !self.disabled)
            .and_then(|id| self.control_target(id));
        if self.focused == target {
            return Vec::new();
        }
        self.focused = target;
        let mut effects = self.press.cancel();
        effects.push(target.map_or(Effect::ClearFocus, Effect::SetFocus));
        effects.push(Effect::RequestRedraw);
        effects
    }

    fn recover_focus(&mut self, index: usize, effects: &mut Vec<Effect>) {
        if self
            .focused
            .is_some_and(|id| id != self.trigger_id && self.remove_index(id).is_none())
        {
            let next = self
                .accepted
                .get(index)
                .or_else(|| self.accepted.last())
                .map_or(self.trigger_id, |file| file.remove_id);
            effects.extend(self.set_focused(Some(next)));
        }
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

        let mut accepted_count = if self.multiple {
            self.accepted.len()
        } else {
            0
        };
        let limit =
            self.max_files
                .unwrap_or(usize::MAX)
                .min(if self.multiple { usize::MAX } else { 1 });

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
            if accepted_count >= limit {
                self.last_rejected.push(RejectedFile {
                    file,
                    reason: FileRejectReason::TooManyFiles,
                });
                continue;
            }
            if !self.multiple {
                self.accepted.clear();
            }
            let remove_id = NodeId(self.next_file_id);
            self.next_file_id = self.next_file_id.saturating_add(1);
            self.accepted.push(AcceptedFile { remove_id, file });
            accepted_count += 1;
        }

        let mut effects = vec![Effect::RequestRedraw];
        self.recover_focus(0, &mut effects);
        effects
    }

    pub fn remove_file(&mut self, index: usize) -> Vec<Effect> {
        if index < self.accepted.len() && !self.disabled {
            self.accepted.remove(index);
            let mut effects = vec![Effect::RequestRedraw];
            self.recover_focus(index, &mut effects);
            effects
        } else {
            Vec::new()
        }
    }

    pub fn clear(&mut self) -> Vec<Effect> {
        self.accepted.clear();
        self.last_rejected.clear();
        let mut effects = vec![Effect::RequestRedraw];
        self.recover_focus(0, &mut effects);
        effects
    }

    fn apply_activation(&mut self, id: NodeId, effects: &mut Vec<Effect>) {
        if let Some(index) = self.remove_index(id) {
            effects.extend(self.remove_file(index));
        }
    }

    pub fn handle_event(&mut self, event: &InputEvent) -> Vec<Effect> {
        if self.disabled {
            return Vec::new();
        }
        let mut effects = match event {
            InputEvent::PointerDown {
                button: PointerButton::Primary,
                target,
                ..
            } => {
                let target = target.and_then(|id| self.control_target(id));
                let mut effects = self.set_focused(target);
                self.press
                    .pointer_down_into(PointerButton::Primary, target, &mut effects);
                effects
            }
            InputEvent::PointerUp { button, target, .. } => self
                .press
                .pointer_up(*button, target.and_then(|id| self.control_target(id))),
            InputEvent::KeyDown {
                key,
                repeat,
                modifiers,
            } if !modifiers.alt && !modifiers.ctrl && !modifiers.meta => match key {
                Key::Enter if !*repeat => self.focused.map_or_else(Vec::new, |id| {
                    let mut effects = self.press.cancel();
                    effects.push(Effect::Activated(id));
                    effects
                }),
                Key::Space => self.press.key_down(key, *repeat, self.focused),
                _ => Vec::new(),
            },
            InputEvent::KeyUp { key: Key::Space } => self.press.key_up(&Key::Space),
            InputEvent::SemanticAction { target, action }
                if *target == self.trigger_id || self.remove_index(*target).is_some() =>
            {
                match action {
                    SemanticAction::Focus => return self.set_focused(Some(*target)),
                    SemanticAction::Click => {
                        let mut effects = self.press.cancel();
                        if *target == self.trigger_id {
                            effects.extend(self.set_focused(Some(*target)));
                        }
                        effects.push(Effect::Activated(*target));
                        effects
                    }
                    _ => Vec::new(),
                }
            }
            InputEvent::WindowFocused(false) => {
                let mut effects = self.press.cancel();
                effects.extend(self.set_drag_over(false));
                effects
            }
            _ => Vec::new(),
        };
        if let Some(id) = effects.iter().find_map(|effect| match effect {
            Effect::Activated(id) => Some(*id),
            _ => None,
        }) {
            self.apply_activation(id, &mut effects);
        }
        effects
    }

    pub fn region_semantics(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        SemanticsNode::new(self.zone_id, Role::Region, label)
            .with_bounds(bounds)
            .with_disabled(self.disabled)
            .with_children(
                std::iter::once(self.trigger_id)
                    .chain(self.accepted.iter().map(|file| file.remove_id)),
            )
    }

    pub fn trigger_semantics(
        &self,
        label: impl Into<Cow<'static, str>>,
        bounds: Rect,
    ) -> SemanticsNode {
        SemanticsNode::new(self.trigger_id, Role::Button, label)
            .with_bounds(bounds)
            .with_disabled(self.disabled)
    }

    pub fn remove_semantics(&self, file: &AcceptedFile, bounds: Rect) -> SemanticsNode {
        SemanticsNode::new(
            file.remove_id,
            Role::Button,
            format!("Remove {}", file.file.name),
        )
        .with_bounds(bounds)
        .with_disabled(self.disabled)
    }

    /// Expose the region, picker button and current attachment removal controls.
    pub fn semantics_nodes(
        &self,
        label: impl Into<Cow<'static, str>>,
        zone_bounds: Rect,
        trigger_bounds: Rect,
    ) -> Vec<SemanticsNode> {
        let mut nodes = Vec::with_capacity(self.accepted.len() + 2);
        nodes.push(self.region_semantics(label, zone_bounds));
        nodes.push(self.trigger_semantics("Choose files", trigger_bounds));
        nodes.extend(
            self.accepted
                .iter()
                .map(|file| self.remove_semantics(file, zone_bounds)),
        );
        nodes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uicraft_behaviors::{Modifiers, Point};

    #[test]
    fn picker_and_remove_activate_only_on_matching_release() {
        let [zone, choose] = [NodeId(1), NodeId(2)];
        let mut files = FileDropZone::new(zone, choose, 10);
        let down = |target| InputEvent::PointerDown {
            button: PointerButton::Primary,
            target,
            position: Point::default(),
        };
        let up = |target| InputEvent::PointerUp {
            button: PointerButton::Primary,
            target,
            position: Point::default(),
        };
        assert!(
            !files
                .handle_event(&down(Some(choose)))
                .contains(&Effect::Activated(choose))
        );
        assert!(
            !files
                .handle_event(&up(None))
                .contains(&Effect::Activated(choose))
        );
        files.handle_event(&down(Some(choose)));
        assert!(
            files
                .handle_event(&up(Some(choose)))
                .contains(&Effect::Activated(choose))
        );
        let space = InputEvent::KeyDown {
            key: Key::Space,
            repeat: false,
            modifiers: Modifiers::default(),
        };
        assert!(
            !files
                .handle_event(&space)
                .contains(&Effect::Activated(choose))
        );
        files.handle_event(&InputEvent::WindowFocused(false));
        assert!(
            files
                .handle_event(&InputEvent::KeyUp { key: Key::Space })
                .is_empty()
        );
        files.handle_event(&space);
        assert!(
            files
                .handle_event(&InputEvent::KeyUp { key: Key::Space })
                .contains(&Effect::Activated(choose))
        );

        files.drop_files(vec![
            DroppedFile::new("one.png", "", 1),
            DroppedFile::new("two.json", "", 2),
        ]);
        let a = files.accepted()[0].remove_id;
        let b = files.accepted()[1].remove_id;
        assert_eq!(files.tab_order().collect::<Vec<_>>(), [choose, a, b]);
        files.handle_event(&down(Some(a)));
        assert_eq!(files.accepted().len(), 2);
        files.handle_event(&up(Some(b)));
        assert_eq!(files.accepted().len(), 2);
        let click = |target| InputEvent::SemanticAction {
            target,
            action: SemanticAction::Click,
        };
        assert!(files.handle_event(&click(a)).contains(&Effect::SetFocus(b)));
        assert_eq!(
            files
                .remove_semantics(&files.accepted()[0], Rect::default())
                .label,
            "Remove two.json"
        );
        assert!(
            files
                .handle_event(&click(b))
                .contains(&Effect::SetFocus(choose))
        );
        assert!(files.accepted().is_empty());
        let mut files = files.with_disabled(true);
        assert!(!files.is_focused());
        assert!(files.tab_order().next().is_none());
        assert!(files.handle_event(&click(choose)).is_empty());
    }

    #[test]
    fn invalid_single_file_replacement_keeps_the_existing_attachment() {
        let mut zone = FileDropZone::new(NodeId(1), NodeId(2), 10)
            .with_multiple(false)
            .with_accept_extensions(["json"])
            .with_max_file_size(10);
        zone.drop_files(vec![DroppedFile::new("old.json", "", 4)]);
        let old = zone.accepted()[0].remove_id;
        zone.set_focused(Some(old));
        zone.drop_files(vec![
            DroppedFile::new("invalid.png", "", 2),
            DroppedFile::new("large.json", "", 20),
        ]);
        assert_eq!(zone.accepted()[0].remove_id, old);
        assert_eq!(zone.focused(), Some(old));
        assert_eq!(zone.last_rejected().len(), 2);

        let effects = zone.drop_files(vec![
            DroppedFile::new("new.JSON", "", 4),
            DroppedFile::new("extra.json", "", 4),
        ]);
        assert_eq!(zone.accepted().len(), 1);
        let new = zone.accepted()[0].remove_id;
        assert_ne!(old, new);
        assert!(effects.contains(&Effect::SetFocus(new)));
        assert_eq!(
            zone.last_rejected()[0].reason,
            FileRejectReason::TooManyFiles
        );
    }
}
