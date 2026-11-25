//! [`FileStorage`]: Lưu trữ bền vững trạng thái UI xuống đĩa cục bộ với atomic write (0 dep mới).
//!
//! Cài đặt [`uicraft_behaviors::UiStorage`] dựa trên [`MemoryStorage::serialize_kv`] / `deserialize_kv`.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use uicraft_behaviors::{MemoryStorage, StorageValue, UiStorage};

/// Kho lưu trữ trạng thái UI ghi xuống 1 tập tin cục bộ an toàn (write-to-temp rồi rename).
#[derive(Debug, Clone)]
pub struct FileStorage {
    path: PathBuf,
    inner: MemoryStorage,
    dirty: bool,
}

impl FileStorage {
    /// Mở (hoặc khởi tạo rỗng nếu chưa tồn tại) tập tin lưu trạng thái UI tại `path`.
    pub fn open(path: impl Into<PathBuf>) -> Self {
        let path = path.into();
        let inner = fs::read_to_string(&path)
            .map(|src| MemoryStorage::deserialize_kv(&src))
            .unwrap_or_default();
        Self {
            path,
            inner,
            dirty: false,
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Ghi toàn bộ trạng thái xuống đĩa một cách an toàn (tạo thư mục cha + ghi file `.tmp` rồi đổi tên).
    pub fn save(&mut self) -> io::Result<()> {
        if let Some(parent) = self.path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        let tmp = self.path.with_extension("uicraft.tmp");
        fs::write(&tmp, self.inner.serialize_kv())?;
        fs::rename(&tmp, &self.path)?;
        self.dirty = false;
        Ok(())
    }

    /// Chỉ ghi xuống đĩa nếu dữ liệu đã thay đổi kể từ lần `save()` trước.
    pub fn save_if_dirty(&mut self) -> io::Result<bool> {
        if !self.dirty {
            return Ok(false);
        }
        self.save()?;
        Ok(true)
    }
}

impl UiStorage for FileStorage {
    fn get(&self, key: &str) -> Option<StorageValue> {
        self.inner.get(key)
    }

    fn set(&mut self, key: &str, value: StorageValue) {
        if self.inner.get(key).as_ref() != Some(&value) {
            self.inner.set(key, value);
            self.dirty = true;
        }
    }

    fn remove(&mut self, key: &str) -> Option<StorageValue> {
        let removed = self.inner.remove(key);
        if removed.is_some() {
            self.dirty = true;
        }
        removed
    }

    fn keys(&self) -> Vec<String> {
        self.inner.keys()
    }
}
