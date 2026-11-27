//! Hộp thoại tệp & thông báo gốc hệ điều hành (Native File / Message Dialogs).
//!
//! - Các kiểu yêu cầu/phản hồi (`FileDialogRequest`, `MessageDialogRequest`, `DialogResponse`)
//!   và [`MockDialogProvider`] luôn sẵn sàng không tốn dependency, cho phép kiểm thử 100%
//!   headless trong `TestHarness` / CI.
//! - Bật feature opt-in `native-dialogs` để dùng [`OsDialogProvider`] gọi trực tiếp
//!   XDG Desktop Portal (Linux thuần Rust, 0 GTK), Cocoa (macOS), hoặc Win32 (Windows) qua `rfd`.

use std::collections::VecDeque;
use std::path::PathBuf;

/// Bộ lọc phần mở rộng tệp cho hộp thoại mở/lưu tệp.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileFilter {
    pub name: String,
    pub extensions: Vec<String>,
}

impl FileFilter {
    pub fn new(name: impl Into<String>, extensions: &[&str]) -> Self {
        Self {
            name: name.into(),
            extensions: extensions.iter().map(|s| (*s).to_string()).collect(),
        }
    }
}

/// Chế độ hộp thoại tệp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileDialogMode {
    OpenFile,
    OpenFiles,
    SaveFile,
    PickFolder,
}

/// Mô tả yêu cầu mở hộp thoại chọn/lưu tệp hoặc thư mục.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDialogRequest {
    pub mode: FileDialogMode,
    pub title: Option<String>,
    pub directory: Option<PathBuf>,
    pub file_name: Option<String>,
    pub filters: Vec<FileFilter>,
}

impl FileDialogRequest {
    pub fn open_file() -> Self {
        Self {
            mode: FileDialogMode::OpenFile,
            title: None,
            directory: None,
            file_name: None,
            filters: Vec::new(),
        }
    }

    pub fn open_files() -> Self {
        Self {
            mode: FileDialogMode::OpenFiles,
            ..Self::open_file()
        }
    }

    pub fn save_file() -> Self {
        Self {
            mode: FileDialogMode::SaveFile,
            ..Self::open_file()
        }
    }

    pub fn pick_folder() -> Self {
        Self {
            mode: FileDialogMode::PickFolder,
            ..Self::open_file()
        }
    }

    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn with_directory(mut self, dir: impl Into<PathBuf>) -> Self {
        self.directory = Some(dir.into());
        self
    }

    pub fn with_file_name(mut self, name: impl Into<String>) -> Self {
        self.file_name = Some(name.into());
        self
    }

    pub fn with_filter(mut self, filter: FileFilter) -> Self {
        self.filters.push(filter);
        self
    }
}

/// Mức độ biểu tượng cho hộp thoại thông báo gốc.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MessageDialogLevel {
    #[default]
    Info,
    Warning,
    Error,
}

/// Bộ nút bấm của hộp thoại thông báo gốc.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MessageDialogButtons {
    #[default]
    Ok,
    OkCancel,
    YesNo,
}

/// Mô tả hộp thoại thông báo / xác nhận gốc hệ điều hành.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageDialogRequest {
    pub title: String,
    pub description: String,
    pub level: MessageDialogLevel,
    pub buttons: MessageDialogButtons,
}

impl MessageDialogRequest {
    pub fn new(title: impl Into<String>, description: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            description: description.into(),
            level: MessageDialogLevel::Info,
            buttons: MessageDialogButtons::Ok,
        }
    }

    pub fn with_level(mut self, level: MessageDialogLevel) -> Self {
        self.level = level;
        self
    }

    pub fn with_buttons(mut self, buttons: MessageDialogButtons) -> Self {
        self.buttons = buttons;
        self
    }
}

/// Kết quả trả về từ hộp thoại tệp hoặc hộp thoại thông báo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DialogResponse {
    Confirmed,
    Cancelled,
    Paths(Vec<PathBuf>),
    /// Feature `native-dialogs` chưa được bật trong bản build hiện tại.
    Unsupported,
}

/// Giao diện trừu tượng hóa hộp thoại gốc để ứng dụng có thể hoán đổi giữa
/// [`OsDialogProvider`] thật và [`MockDialogProvider`] khi chạy kiểm thử headless.
pub trait DialogProvider {
    fn show_file_dialog(&mut self, request: &FileDialogRequest) -> DialogResponse;
    fn show_message_dialog(&mut self, request: &MessageDialogRequest) -> DialogResponse;
}

/// Provider giả lập deterministic dùng cho kiểm thử tự động (0 OS popup).
#[derive(Debug, Default)]
pub struct MockDialogProvider {
    scripted: VecDeque<DialogResponse>,
    file_requests: Vec<FileDialogRequest>,
    message_requests: Vec<MessageDialogRequest>,
}

impl MockDialogProvider {
    pub fn new() -> Self {
        Self::default()
    }

    /// Xếp sẵn một phản hồi vào hàng đợi FIFO.
    pub fn push_response(&mut self, response: DialogResponse) {
        self.scripted.push_back(response);
    }

    pub fn recorded_file_requests(&self) -> &[FileDialogRequest] {
        &self.file_requests
    }

    pub fn recorded_message_requests(&self) -> &[MessageDialogRequest] {
        &self.message_requests
    }
}

impl DialogProvider for MockDialogProvider {
    fn show_file_dialog(&mut self, request: &FileDialogRequest) -> DialogResponse {
        self.file_requests.push(request.clone());
        self.scripted
            .pop_front()
            .unwrap_or(DialogResponse::Cancelled)
    }

    fn show_message_dialog(&mut self, request: &MessageDialogRequest) -> DialogResponse {
        self.message_requests.push(request.clone());
        self.scripted
            .pop_front()
            .unwrap_or(DialogResponse::Cancelled)
    }
}

/// Provider hộp thoại gốc hệ điều hành (khi bật feature `native-dialogs`).
#[derive(Debug, Default, Clone, Copy)]
pub struct OsDialogProvider;

impl DialogProvider for OsDialogProvider {
    fn show_file_dialog(&mut self, request: &FileDialogRequest) -> DialogResponse {
        show_file_dialog(request)
    }

    fn show_message_dialog(&mut self, request: &MessageDialogRequest) -> DialogResponse {
        show_message_dialog(request)
    }
}

/// Hiển thị hộp thoại chọn/lưu tệp gốc hệ điều hành (cần feature `native-dialogs`).
#[cfg(feature = "native-dialogs")]
pub fn show_file_dialog(request: &FileDialogRequest) -> DialogResponse {
    let mut dialog = rfd::FileDialog::new();
    if let Some(title) = &request.title {
        dialog = dialog.set_title(title);
    }
    if let Some(dir) = &request.directory {
        dialog = dialog.set_directory(dir);
    }
    if let Some(name) = &request.file_name {
        dialog = dialog.set_file_name(name);
    }
    for filter in &request.filters {
        let exts: Vec<&str> = filter.extensions.iter().map(String::as_str).collect();
        dialog = dialog.add_filter(&filter.name, &exts);
    }

    match request.mode {
        FileDialogMode::OpenFile => match dialog.pick_file() {
            Some(path) => DialogResponse::Paths(vec![path]),
            None => DialogResponse::Cancelled,
        },
        FileDialogMode::OpenFiles => match dialog.pick_files() {
            Some(paths) if !paths.is_empty() => DialogResponse::Paths(paths),
            _ => DialogResponse::Cancelled,
        },
        FileDialogMode::SaveFile => match dialog.save_file() {
            Some(path) => DialogResponse::Paths(vec![path]),
            None => DialogResponse::Cancelled,
        },
        FileDialogMode::PickFolder => match dialog.pick_folder() {
            Some(path) => DialogResponse::Paths(vec![path]),
            None => DialogResponse::Cancelled,
        },
    }
}

/// Bản dự phòng khi feature `native-dialogs` không được bật.
#[cfg(not(feature = "native-dialogs"))]
pub fn show_file_dialog(_request: &FileDialogRequest) -> DialogResponse {
    DialogResponse::Unsupported
}

/// Hiển thị hộp thoại thông báo gốc hệ điều hành (cần feature `native-dialogs`).
#[cfg(feature = "native-dialogs")]
pub fn show_message_dialog(request: &MessageDialogRequest) -> DialogResponse {
    let level = match request.level {
        MessageDialogLevel::Info => rfd::MessageLevel::Info,
        MessageDialogLevel::Warning => rfd::MessageLevel::Warning,
        MessageDialogLevel::Error => rfd::MessageLevel::Error,
    };
    let buttons = match request.buttons {
        MessageDialogButtons::Ok => rfd::MessageButtons::Ok,
        MessageDialogButtons::OkCancel => rfd::MessageButtons::OkCancel,
        MessageDialogButtons::YesNo => rfd::MessageButtons::YesNo,
    };
    let result = rfd::MessageDialog::new()
        .set_title(&request.title)
        .set_description(&request.description)
        .set_level(level)
        .set_buttons(buttons)
        .show();

    match result {
        rfd::MessageDialogResult::Ok | rfd::MessageDialogResult::Yes => DialogResponse::Confirmed,
        _ => DialogResponse::Cancelled,
    }
}

/// Bản dự phòng khi feature `native-dialogs` không được bật.
#[cfg(not(feature = "native-dialogs"))]
pub fn show_message_dialog(_request: &MessageDialogRequest) -> DialogResponse {
    DialogResponse::Unsupported
}
