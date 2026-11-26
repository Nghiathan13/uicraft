//! Persistent UI State Storage abstraction (`UiStorage`, `StorageValue`, `MemoryStorage`) — 0 deps.
//!
//! Spec: Web Storage / Desktop Persistent UI State (`UiStorage` key-value store)
//!
//! Dùng để lưu trạng thái UI bền vững giữa các phiên (kích thước `Resizable` panel, theme đã chọn,
//! trạng thái đóng/mở sidebar, danh sách lệnh dùng gần đây...). `uicraft-runtime` cung cấp thêm
//! `FileStorage` ghi xuống đĩa an toàn (atomic write).

use std::collections::BTreeMap;

/// Giá trị nguyên thủy có thể lưu trữ không cần `serde`.
#[derive(Debug, Clone, PartialEq)]
pub enum StorageValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
}

impl StorageValue {
    pub fn as_bool(&self) -> Option<bool> {
        match *self {
            Self::Bool(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_i64(&self) -> Option<i64> {
        match *self {
            Self::Int(v) => Some(v),
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match *self {
            Self::Float(v) => Some(v),
            Self::Int(v) => Some(v as f64),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Text(s) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Mã hóa gọn thành 1 dòng ASCII/UTF-8 không xuống dòng (0 deps).
    pub fn encode(&self) -> String {
        match self {
            Self::Bool(v) => format!("b:{v}"),
            Self::Int(v) => format!("i:{v}"),
            Self::Float(v) => format!("f:{v}"),
            Self::Text(s) => {
                let escaped = s
                    .replace('\\', "\\\\")
                    .replace('\n', "\\n")
                    .replace('\r', "\\r");
                format!("s:{escaped}")
            }
        }
    }

    /// Giải mã từ chuỗi do [`Self::encode`] tạo ra.
    pub fn decode(raw: &str) -> Option<Self> {
        let (tag, body) = raw.split_once(':')?;
        match tag {
            "b" => body.parse::<bool>().ok().map(Self::Bool),
            "i" => body.parse::<i64>().ok().map(Self::Int),
            "f" => body
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite())
                .map(Self::Float),
            "s" => {
                let mut out = String::with_capacity(body.len());
                let mut chars = body.chars();
                while let Some(c) = chars.next() {
                    if c == '\\' {
                        match chars.next() {
                            Some('n') => out.push('\n'),
                            Some('r') => out.push('\r'),
                            Some('\\') => out.push('\\'),
                            Some(other) => {
                                out.push('\\');
                                out.push(other);
                            }
                            None => out.push('\\'),
                        }
                    } else {
                        out.push(c);
                    }
                }
                Some(Self::Text(out))
            }
            _ => None,
        }
    }
}

/// Giao diện lưu trữ key-value cho trạng thái UI.
pub trait UiStorage {
    fn get(&self, key: &str) -> Option<StorageValue>;
    fn set(&mut self, key: &str, value: StorageValue);
    fn remove(&mut self, key: &str) -> Option<StorageValue>;
    fn keys(&self) -> Vec<String>;

    fn get_bool(&self, key: &str, default: bool) -> bool {
        self.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
    }

    fn get_i64(&self, key: &str, default: i64) -> i64 {
        self.get(key).and_then(|v| v.as_i64()).unwrap_or(default)
    }

    fn get_f64(&self, key: &str, default: f64) -> f64 {
        self.get(key).and_then(|v| v.as_f64()).unwrap_or(default)
    }

    fn get_text(&self, key: &str, default: &str) -> String {
        self.get(key)
            .and_then(|v| match v {
                StorageValue::Text(s) => Some(s),
                _ => None,
            })
            .unwrap_or_else(|| default.to_string())
    }
}

/// Kho lưu trữ trong bộ nhớ (`BTreeMap` có thứ tự tất định) dùng cho unit test & serialize/deserialize.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct MemoryStorage {
    entries: BTreeMap<String, StorageValue>,
}

impl MemoryStorage {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// Xuất toàn bộ bảng thành định dạng văn bản gọn (`key=encoded\n`) không cần dependency ngoài.
    pub fn serialize_kv(&self) -> String {
        let mut out = String::new();
        for (k, v) in &self.entries {
            if k.contains('\n') || k.contains('=') {
                continue;
            }
            out.push_str(k);
            out.push('=');
            out.push_str(&v.encode());
            out.push('\n');
        }
        out
    }

    /// Khôi phục từ chuỗi văn bản do [`Self::serialize_kv`] tạo ra (bỏ qua dòng lỗi an toàn).
    pub fn deserialize_kv(src: &str) -> Self {
        let mut map = BTreeMap::new();
        for line in src.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            if let Some((k, raw_v)) = trimmed.split_once('=')
                && let Some(val) = StorageValue::decode(raw_v)
            {
                map.insert(k.to_string(), val);
            }
        }
        Self { entries: map }
    }
}

impl UiStorage for MemoryStorage {
    fn get(&self, key: &str) -> Option<StorageValue> {
        self.entries.get(key).cloned()
    }

    fn set(&mut self, key: &str, value: StorageValue) {
        self.entries.insert(key.to_string(), value);
    }

    fn remove(&mut self, key: &str) -> Option<StorageValue> {
        self.entries.remove(key)
    }

    fn keys(&self) -> Vec<String> {
        self.entries.keys().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_storage_round_trips_all_value_types_and_escapes() {
        let mut s = MemoryStorage::new();
        s.set("sidebar.open", StorageValue::Bool(true));
        s.set("editor.tab_size", StorageValue::Int(4));
        s.set("split.ratio", StorageValue::Float(0.35));
        s.set(
            "recent.note",
            StorageValue::Text("line1\nline2\\path".into()),
        );

        let serialized = s.serialize_kv();
        let restored = MemoryStorage::deserialize_kv(&serialized);
        assert_eq!(restored, s);
        assert!(restored.get_bool("sidebar.open", false));
        assert_eq!(restored.get_i64("editor.tab_size", 2), 4);
        assert!((restored.get_f64("split.ratio", 0.5) - 0.35).abs() < 1e-9);
        assert_eq!(restored.get_text("recent.note", ""), "line1\nline2\\path");
    }
}
