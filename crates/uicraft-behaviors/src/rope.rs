//! Cấu trúc dữ liệu **B-Tree Rope** thuần Rust (0 runtime dependencies) — Wave 8 Pha 8.4:
//! - Chỉnh sửa $O(\log N)$ mượt mà trên tài liệu **100.000+ dòng / 10+ MB** mà không dịch chuyển mảng bộ nhớ.
//! - Mọi nút lưu tóm tắt `(byte_len, line_breaks)` nên:
//!   - `len_bytes()`, `line_count()`: **$O(1)$**
//!   - `line_to_byte(line)`, `byte_to_line(byte)`: **$O(\log N)$**
//!   - `insert(byte, s)`, `remove(range)`, `replace(range, s)`: **$O(\log N)$**
//!   - `line(idx)`, `lines_in_range(range)`: **$O(\log N + K)$** — lý tưởng cho Virtual Viewport $O(1)$!
//! - Mọi lá luôn tách đúng trên biên UTF-8 hợp lệ (không bao giờ panic với tiếng Việt / Emoji).
//!
//! Spec: Xi-Editor / Zed B-Tree Rope Data Structure

use std::fmt;
use std::ops::Range;

const MAX_LEAF_BYTES: usize = 1024;
const SPLIT_TARGET_BYTES: usize = 512;
const MAX_CHILDREN: usize = 16;

#[derive(Debug, Clone)]
enum Node {
    Leaf {
        text: String,
        line_breaks: usize,
    },
    Internal {
        children: Vec<Node>,
        byte_len: usize,
        line_breaks: usize,
    },
}

impl Node {
    #[inline]
    fn byte_len(&self) -> usize {
        match self {
            Self::Leaf { text, .. } => text.len(),
            Self::Internal { byte_len, .. } => *byte_len,
        }
    }

    #[inline]
    fn line_breaks(&self) -> usize {
        match self {
            Self::Leaf { line_breaks, .. } => *line_breaks,
            Self::Internal { line_breaks, .. } => *line_breaks,
        }
    }

    fn leaf(text: String) -> Self {
        let line_breaks = count_newlines(&text);
        Self::Leaf { text, line_breaks }
    }

    fn internal(children: Vec<Node>) -> Self {
        let byte_len = children.iter().map(Node::byte_len).sum();
        let line_breaks = children.iter().map(Node::line_breaks).sum();
        Self::Internal {
            children,
            byte_len,
            line_breaks,
        }
    }

    fn recompute_meta(&mut self) {
        if let Self::Internal {
            children,
            byte_len,
            line_breaks,
        } = self
        {
            *byte_len = children.iter().map(Node::byte_len).sum();
            *line_breaks = children.iter().map(Node::line_breaks).sum();
        }
    }

    /// Chèn `insert_str` tại `local_byte` (đã căn biên UTF-8); trả về `Some(right_sibling)` nếu nút bị tách đôi.
    fn insert(&mut self, local_byte: usize, insert_str: &str) -> Option<Node> {
        match self {
            Self::Leaf { text, line_breaks } => {
                let pos = clamp_utf8(text, local_byte);
                text.insert_str(pos, insert_str);
                *line_breaks += count_newlines(insert_str);
                if text.len() > MAX_LEAF_BYTES {
                    let split_at = find_utf8_split(text, text.len() / 2);
                    let right_text = text.split_off(split_at);
                    let right_breaks = count_newlines(&right_text);
                    *line_breaks -= right_breaks;
                    Some(Self::Leaf {
                        text: right_text,
                        line_breaks: right_breaks,
                    })
                } else {
                    None
                }
            }
            Self::Internal { children, .. } => {
                let mut acc = 0usize;
                let mut target_idx = children.len().saturating_sub(1);
                for (i, ch) in children.iter().enumerate() {
                    let next_acc = acc + ch.byte_len();
                    if local_byte <= next_acc || i + 1 == children.len() {
                        target_idx = i;
                        break;
                    }
                    acc = next_acc;
                }
                let child_offset = local_byte.saturating_sub(acc);
                if let Some(right) = children[target_idx].insert(child_offset, insert_str) {
                    children.insert(target_idx + 1, right);
                }
                if children.len() > MAX_CHILDREN {
                    let mid = children.len() / 2;
                    let right_children = children.split_off(mid);
                    self.recompute_meta();
                    Some(Self::internal(right_children))
                } else {
                    self.recompute_meta();
                    None
                }
            }
        }
    }

    /// Xóa dải `[start..end)` (tọa độ cục bộ trong nút này). Trả `true` nếu nút trở nên rỗng hoàn toàn.
    fn remove(&mut self, start: usize, end: usize) -> bool {
        if start >= end {
            return self.byte_len() == 0;
        }
        match self {
            Self::Leaf { text, line_breaks } => {
                let s = clamp_utf8(text, start);
                let e = clamp_utf8(text, end);
                if s < e {
                    let removed_nl = count_newlines(&text[s..e]);
                    text.drain(s..e);
                    *line_breaks = line_breaks.saturating_sub(removed_nl);
                }
                text.is_empty()
            }
            Self::Internal { children, .. } => {
                let mut offset = 0usize;
                let mut i = 0usize;
                while i < children.len() {
                    let clen = children[i].byte_len();
                    let c_start = offset;
                    let c_end = offset + clen;
                    offset = c_end;

                    if c_end <= start {
                        i += 1;
                        continue;
                    }
                    if c_start >= end {
                        break;
                    }

                    let rel_s = start.saturating_sub(c_start);
                    let rel_e = end.min(c_end) - c_start;
                    if (rel_s == 0 && rel_e == clen) || children[i].remove(rel_s, rel_e) {
                        children.remove(i);
                    } else {
                        i += 1;
                    }
                }
                let empty = children.is_empty();
                self.recompute_meta();
                empty
            }
        }
    }

    fn line_to_byte(&self, target_nl: usize) -> usize {
        if target_nl == 0 {
            return 0;
        }
        match self {
            Self::Leaf { text, .. } => {
                let mut seen = 0usize;
                for (i, b) in text.bytes().enumerate() {
                    if b == b'\n' {
                        seen += 1;
                        if seen == target_nl {
                            return i + 1;
                        }
                    }
                }
                text.len()
            }
            Self::Internal { children, .. } => {
                let mut nl_acc = 0usize;
                let mut byte_acc = 0usize;
                for ch in children {
                    let c_nl = ch.line_breaks();
                    if nl_acc + c_nl >= target_nl {
                        return byte_acc + ch.line_to_byte(target_nl - nl_acc);
                    }
                    nl_acc += c_nl;
                    byte_acc += ch.byte_len();
                }
                byte_acc
            }
        }
    }

    fn byte_to_line(&self, local_byte: usize) -> usize {
        match self {
            Self::Leaf { text, .. } => {
                let pos = clamp_utf8(text, local_byte);
                count_newlines(&text[..pos])
            }
            Self::Internal { children, .. } => {
                let mut byte_acc = 0usize;
                let mut nl_acc = 0usize;
                for ch in children {
                    let clen = ch.byte_len();
                    if local_byte <= byte_acc + clen {
                        return nl_acc + ch.byte_to_line(local_byte - byte_acc);
                    }
                    byte_acc += clen;
                    nl_acc += ch.line_breaks();
                }
                nl_acc
            }
        }
    }

    fn collect_slice(&self, start: usize, end: usize, out: &mut String) {
        if start >= end {
            return;
        }
        match self {
            Self::Leaf { text, .. } => {
                let s = clamp_utf8(text, start);
                let e = clamp_utf8(text, end);
                if s < e {
                    out.push_str(&text[s..e]);
                }
            }
            Self::Internal { children, .. } => {
                let mut offset = 0usize;
                for ch in children {
                    let clen = ch.byte_len();
                    let c_start = offset;
                    let c_end = offset + clen;
                    offset = c_end;

                    if c_end <= start {
                        continue;
                    }
                    if c_start >= end {
                        break;
                    }
                    let rel_s = start.saturating_sub(c_start);
                    let rel_e = end.min(c_end) - c_start;
                    ch.collect_slice(rel_s, rel_e, out);
                }
            }
        }
    }

    fn clamp_char_boundary(&self, local_byte: usize) -> usize {
        match self {
            Self::Leaf { text, .. } => clamp_utf8(text, local_byte),
            Self::Internal { children, .. } => {
                let mut offset = 0usize;
                for ch in children {
                    let clen = ch.byte_len();
                    if local_byte <= offset + clen {
                        return offset + ch.clamp_char_boundary(local_byte - offset);
                    }
                    offset += clen;
                }
                offset
            }
        }
    }
}

/// Bộ đệm văn bản **B-Tree Rope** $O(\log N)$ cho tài liệu lớn (**100.000+ dòng / 10+ MB**, 0 deps).
#[derive(Debug, Clone)]
pub struct Rope {
    root: Node,
}

impl Default for Rope {
    fn default() -> Self {
        Self::new()
    }
}

impl Rope {
    pub fn new() -> Self {
        Self {
            root: Node::leaf(String::new()),
        }
    }

    /// Dựng cây Rope cân bằng $O(N)$ theo chiều từ đáy lên cho chuỗi đầu vào kích thước bất kỳ.
    pub fn from_text(input: &str) -> Self {
        if input.is_empty() {
            return Self::new();
        }
        // Chuẩn hóa \r\n -> \n khi nạp tài liệu.
        let owned;
        let src = if input.contains('\r') {
            owned = input.replace("\r\n", "\n").replace('\r', "\n");
            owned.as_str()
        } else {
            input
        };

        let mut nodes: Vec<Node> = Vec::with_capacity((src.len() / SPLIT_TARGET_BYTES).max(1));
        let mut pos = 0usize;
        while pos < src.len() {
            let target = (pos + SPLIT_TARGET_BYTES).min(src.len());
            let end = if target == src.len() {
                src.len()
            } else {
                find_utf8_split(src, target)
            };
            nodes.push(Node::leaf(src[pos..end].to_string()));
            pos = end;
        }

        while nodes.len() > 1 {
            let mut parents = Vec::with_capacity(nodes.len().div_ceil(MAX_CHILDREN / 2));
            let mut iter = nodes.into_iter();
            loop {
                let chunk: Vec<Node> = iter.by_ref().take(MAX_CHILDREN / 2).collect();
                if chunk.is_empty() {
                    break;
                }
                parents.push(Node::internal(chunk));
            }
            nodes = parents;
        }

        Self {
            root: nodes.pop().unwrap_or_else(|| Node::leaf(String::new())),
        }
    }

    /// Tổng số byte UTF-8 trong tài liệu — $O(1)$.
    #[inline]
    pub fn len_bytes(&self) -> usize {
        self.root.byte_len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.len_bytes() == 0
    }

    /// Tổng số dòng logic (`>= 1`) — $O(1)$.
    #[inline]
    pub fn line_count(&self) -> usize {
        self.root.line_breaks() + 1
    }

    /// Đưa chỉ số byte về biên ký tự UTF-8 hợp lệ gần nhất bên trái — $O(\log N)$.
    pub fn clamp_char_boundary(&self, byte_idx: usize) -> usize {
        let clamped = byte_idx.min(self.len_bytes());
        self.root.clamp_char_boundary(clamped)
    }

    /// Trả về byte index đầu dòng `line_idx` (`0..line_count()`) — $O(\log N)$.
    pub fn line_to_byte(&self, line_idx: usize) -> usize {
        if line_idx == 0 {
            return 0;
        }
        if line_idx >= self.line_count() {
            return self.len_bytes();
        }
        self.root.line_to_byte(line_idx)
    }

    /// Trả về chỉ số dòng chứa `byte_idx` — $O(\log N)$.
    pub fn byte_to_line(&self, byte_idx: usize) -> usize {
        let clamped = byte_idx.min(self.len_bytes());
        self.root.byte_to_line(clamped)
    }

    /// Trích xuất dải byte `range` thành `String` — $O(\log N + \text{len})$.
    pub fn slice(&self, range: Range<usize>) -> String {
        let s = self.clamp_char_boundary(range.start);
        let e = self.clamp_char_boundary(range.end);
        if s >= e {
            return String::new();
        }
        let mut out = String::with_capacity(e - s);
        self.root.collect_slice(s, e, &mut out);
        out
    }

    /// Dải byte `(start, end_without_newline)` của dòng `line_idx` — $O(\log N)$.
    pub fn line_byte_range(&self, line_idx: usize) -> Range<usize> {
        let total_lines = self.line_count();
        if line_idx >= total_lines {
            let end = self.len_bytes();
            return end..end;
        }
        let start = self.line_to_byte(line_idx);
        let next_start = if line_idx + 1 < total_lines {
            self.line_to_byte(line_idx + 1)
        } else {
            self.len_bytes()
        };
        let end = if line_idx + 1 < total_lines && next_start > start {
            next_start - 1 // Bỏ ký tự '\n' cuối dòng
        } else {
            next_start
        };
        start..end
    }

    /// Lấy nội dung dòng `line_idx` (không gồm ký tự `\n`) — $O(\log N + \text{line\_len})$.
    pub fn line(&self, line_idx: usize) -> String {
        self.slice(self.line_byte_range(line_idx))
    }

    /// Lấy nhanh toàn bộ các dòng trong dải hiển thị `visible_lines` (dùng cho Virtual Viewport $O(1)$!).
    /// Chỉ đọc đúng 1 lát cắt duy nhất từ cây Rope rồi tách theo `\n` — $O(\log N + K)$.
    pub fn lines_in_range(&self, lines: Range<usize>) -> Vec<String> {
        let total = self.line_count();
        let start_line = lines.start.min(total);
        let end_line = lines.end.min(total);
        if start_line >= end_line {
            return Vec::new();
        }
        let byte_start = self.line_to_byte(start_line);
        let byte_end = if end_line < total {
            self.line_to_byte(end_line).saturating_sub(1)
        } else {
            self.len_bytes()
        };
        let chunk = self.slice(byte_start..byte_end);
        chunk.split('\n').map(str::to_string).collect()
    }

    /// Chèn chuỗi `text` tại `byte_idx` — $O(\log N)$.
    /// Nếu chuỗi chèn lớn hơn `MAX_LEAF_BYTES`, tự động chèn theo khối để giữ cây luôn cân bằng!
    pub fn insert(&mut self, byte_idx: usize, text: &str) {
        if text.is_empty() {
            return;
        }
        let owned;
        let normalized = if text.contains('\r') {
            owned = text.replace("\r\n", "\n").replace('\r', "\n");
            owned.as_str()
        } else {
            text
        };

        let mut cursor = self.clamp_char_boundary(byte_idx);
        let mut pos = 0usize;
        while pos < normalized.len() {
            let target = (pos + SPLIT_TARGET_BYTES).min(normalized.len());
            let end = if target == normalized.len() {
                normalized.len()
            } else {
                find_utf8_split(normalized, target)
            };
            let piece = &normalized[pos..end];
            if let Some(right) = self.root.insert(cursor, piece) {
                let old_root = std::mem::replace(&mut self.root, Node::leaf(String::new()));
                self.root = Node::internal(vec![old_root, right]);
            }
            cursor += piece.len();
            pos = end;
        }
    }

    /// Xóa dải byte `range` — $O(\log N)$.
    pub fn remove(&mut self, range: Range<usize>) {
        let s = self.clamp_char_boundary(range.start);
        let e = self.clamp_char_boundary(range.end);
        if s >= e {
            return;
        }
        let became_empty = self.root.remove(s, e);
        if became_empty {
            self.root = Node::leaf(String::new());
            return;
        }
        // Nén gốc nếu chỉ còn 1 nhánh con để giữ độ cao cây tối ưu.
        loop {
            let single_child =
                matches!(&self.root, Node::Internal { children, .. } if children.len() == 1);
            if single_child {
                if let Node::Internal { mut children, .. } =
                    std::mem::replace(&mut self.root, Node::leaf(String::new()))
                {
                    self.root = children.pop().unwrap_or_else(|| Node::leaf(String::new()));
                }
            } else {
                break;
            }
        }
    }

    /// Thay thế dải byte `range` bằng `text` — $O(\log N)$.
    pub fn replace(&mut self, range: Range<usize>, text: &str) {
        let s = self.clamp_char_boundary(range.start);
        let e = self.clamp_char_boundary(range.end);
        if s < e {
            self.remove(s..e);
        }
        if !text.is_empty() {
            self.insert(s, text);
        }
    }

    /// Xuất toàn bộ nội dung tài liệu thành `String`.
    pub fn to_string_full(&self) -> String {
        self.slice(0..self.len_bytes())
    }
}

impl fmt::Display for Rope {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_string_full())
    }
}

#[inline]
fn count_newlines(s: &str) -> usize {
    s.bytes().filter(|&b| b == b'\n').count()
}

#[inline]
fn clamp_utf8(s: &str, idx: usize) -> usize {
    let mut pos = idx.min(s.len());
    while pos > 0 && !s.is_char_boundary(pos) {
        pos -= 1;
    }
    pos
}

#[inline]
fn find_utf8_split(s: &str, approx: usize) -> usize {
    let mut pos = approx.min(s.len());
    while pos < s.len() && !s.is_char_boundary(pos) {
        pos += 1;
    }
    if pos == 0 && !s.is_empty() {
        pos = s.chars().next().map_or(0, char::len_utf8);
    }
    pos
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rope_handles_100k_lines_insert_remove_and_o_log_n_viewport_slice() {
        let mut raw = String::with_capacity(4_500_000);
        for i in 0..100_000usize {
            if i > 0 {
                raw.push('\n');
            }
            raw.push_str(&format!("let row_{i:06} = \"Xin chào Rust #{i}\";"));
        }
        let mut rope = Rope::from_text(&raw);
        assert_eq!(rope.line_count(), 100_000);
        assert_eq!(rope.len_bytes(), raw.len());

        // Tra cứu O(log N) dòng 75_000
        assert_eq!(
            rope.line(75_000),
            "let row_075000 = \"Xin chào Rust #75000\";"
        );
        let b75 = rope.line_to_byte(75_000);
        assert_eq!(rope.byte_to_line(b75), 75_000);

        // Chèn vào giữa dòng 50_000 -> tổng số dòng tăng đúng +1 khi chèn '\n'
        let b50 = rope.line_to_byte(50_000);
        rope.insert(b50, "// Dòng mới chèn ở vị trí 50k 🇻🇳\n");
        assert_eq!(rope.line_count(), 100_001);
        assert_eq!(rope.line(50_000), "// Dòng mới chèn ở vị trí 50k 🇻🇳");
        assert_eq!(
            rope.line(50_001),
            "let row_050000 = \"Xin chào Rust #50000\";"
        );

        // Virtual viewport chỉ lấy đúng 30 dòng quanh 50_000
        let vis = rope.lines_in_range(49_999..50_004);
        assert_eq!(vis.len(), 5);
        assert_eq!(vis[1], "// Dòng mới chèn ở vị trí 50k 🇻🇳");

        // Xóa chính dòng vừa chèn -> khôi phục nguyên vẹn 100_000 dòng
        let del_end = rope.line_to_byte(50_001);
        rope.remove(b50..del_end);
        assert_eq!(rope.line_count(), 100_000);
        assert_eq!(
            rope.line(50_000),
            "let row_050000 = \"Xin chào Rust #50000\";"
        );
    }

    #[test]
    fn rope_matches_reference_string_across_many_edits_with_unicode() {
        let mut rope = Rope::from_text("Khởi tạo\nDòng 2 🦀\nDòng 3 👨‍👩‍👧‍👦");
        let mut ref_str = "Khởi tạo\nDòng 2 🦀\nDòng 3 👨‍👩‍👧‍👦".to_string();

        for step in 0..80usize {
            let pos = rope.clamp_char_boundary((step * 17) % (rope.len_bytes() + 1));
            let piece = format!("[s{step}:á]\n");
            rope.insert(pos, &piece);
            ref_str.insert_str(pos, &piece);
            assert_eq!(rope.to_string_full(), ref_str);
            assert_eq!(
                rope.line_count(),
                ref_str.bytes().filter(|&b| b == b'\n').count() + 1
            );

            if rope.len_bytes() > 20 {
                let s = rope.clamp_char_boundary((step * 13) % (rope.len_bytes() - 10));
                let e = rope.clamp_char_boundary((s + 7).min(rope.len_bytes()));
                rope.remove(s..e);
                ref_str.drain(s..e);
                assert_eq!(rope.to_string_full(), ref_str);
            }
        }
    }
}
