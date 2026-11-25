//! OS Clipboard bridge với fallback bộ nhớ trong (in-memory) an toàn cho headless / CI.
//!
//! Khi bật feature `clipboard` (mặc định), đọc/ghi thẳng clipboard hệ điều hành (Linux X11/Wayland,
//! macOS NSPasteboard, Windows Win32) qua `arboard`. Nếu môi trường không có display server
//! (vd CI hoặc `TestHarness`), tự động fallback sang bộ nhớ đệm nội bộ mà không bao giờ panic.

/// Bộ quản lý Clipboard cho cửa sổ Runtime.
#[derive(Default)]
pub struct OsClipboard {
    #[cfg(feature = "clipboard")]
    native: Option<arboard::Clipboard>,
    fallback: String,
}

impl OsClipboard {
    /// Khởi tạo kết nối OS Clipboard (tự động hạ êm xuống fallback nếu không có display server).
    pub fn new() -> Self {
        #[cfg(feature = "clipboard")]
        {
            let native = arboard::Clipboard::new().ok();
            Self {
                native,
                fallback: String::new(),
            }
        }
        #[cfg(not(feature = "clipboard"))]
        {
            Self {
                fallback: String::new(),
            }
        }
    }

    /// Ghi chuỗi văn bản vào OS Clipboard (đồng thời cập nhật bản sao fallback).
    pub fn set_text(&mut self, text: impl Into<String>) {
        let s = text.into();
        self.fallback = s.clone();
        #[cfg(feature = "clipboard")]
        if let Some(cb) = self.native.as_mut() {
            let _ = cb.set_text(s);
        }
    }

    /// Đọc chuỗi văn bản từ OS Clipboard (nếu lỗi hoặc chưa có display, trả về fallback).
    pub fn get_text(&mut self) -> Option<String> {
        #[cfg(feature = "clipboard")]
        if let Some(cb) = self.native.as_mut()
            && let Ok(text) = cb.get_text()
        {
            self.fallback = text.clone();
            return Some(text);
        }
        if self.fallback.is_empty() {
            None
        } else {
            Some(self.fallback.clone())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_round_trip_never_panics() {
        let mut cb = OsClipboard {
            #[cfg(feature = "clipboard")]
            native: None,
            fallback: String::new(),
        };
        assert_eq!(cb.get_text(), None);
        cb.set_text("Hello UICraft");
        assert_eq!(cb.get_text().as_deref(), Some("Hello UICraft"));
    }
}
