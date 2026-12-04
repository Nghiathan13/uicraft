//! **Live Token / StyleSheet Hot-Reload** (JSON & TOML) — 100% opt-in, **KHÔNG chứa màu/theme cứng**.
//!
//! User tự định nghĩa các Design Tokens (`tokens`) và quy tắc style theo trạng thái (`parts.<name>.base`
//! và `parts.<name>.when.<flags>`) trong file `.json` hoặc `.toml`, sau đó dùng [`StyleHotReloader`]
//! để nạp nóng giao diện tức thì mà **không cần biên dịch lại**!
//! Nếu user đang gõ dở gây lỗi cú pháp, [`StyleHotReloader`] tự động giữ nguyên bản hợp lệ gần nhất.

use std::collections::HashMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde_json::Value;

use crate::scene::{Color, TextAlign};
use crate::style::{BoxStyle, PartStateFlags, Style, WcagLevel, contrast_ratio};
use crate::text::{FontFamily, SubpixelMode, TextOverflow};

/// Lỗi đọc hoặc phân tích file StyleSheet JSON/TOML.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StyleSheetError {
    Io(String),
    Parse(String),
    InvalidToken(String),
}

impl fmt::Display for StyleSheetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(msg) => write!(f, "StyleSheet I/O error: {msg}"),
            Self::Parse(msg) => write!(f, "StyleSheet parse error: {msg}"),
            Self::InvalidToken(msg) => write!(f, "StyleSheet token error: {msg}"),
        }
    }
}

impl std::error::Error for StyleSheetError {}

/// Giá trị của một Design Token do user tự định nghĩa.
#[derive(Debug, Clone, PartialEq)]
pub enum TokenValue {
    Color(Color),
    Number(f32),
    Bool(bool),
    Text(String),
}

/// Bảng quy tắc Design Tokens + Unstyled Part Styles do user định nghĩa từ file JSON hoặc TOML.
#[derive(Debug, Clone, Default)]
pub struct StyleSheet {
    name: Option<String>,
    tokens: HashMap<String, TokenValue>,
    parts: HashMap<String, Style>,
}

impl StyleSheet {
    pub fn new() -> Self {
        Self::default()
    }

    /// Tên tùy chọn của bảng style (nếu user khai báo `"name": "..."`).
    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    pub fn token(&self, key: &str) -> Option<&TokenValue> {
        self.tokens.get(key)
    }

    pub fn color(&self, key: &str) -> Option<Color> {
        match self.tokens.get(key) {
            Some(TokenValue::Color(c)) => Some(*c),
            _ => None,
        }
    }

    pub fn number(&self, key: &str) -> Option<f32> {
        match self.tokens.get(key) {
            Some(TokenValue::Number(n)) => Some(*n),
            _ => None,
        }
    }

    pub fn text(&self, key: &str) -> Option<&str> {
        match self.tokens.get(key) {
            Some(TokenValue::Text(s)) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Lấy [`Style`] đã biên dịch cho một Unstyled Part theo tên (trả [`Style::new()`] trống nếu không có).
    pub fn style(&self, part_name: &str) -> Style {
        self.parts.get(part_name).cloned().unwrap_or_default()
    }

    pub fn part_names(&self) -> impl Iterator<Item = &str> {
        self.parts.keys().map(String::as_str)
    }

    /// Kiểm tra nhanh độ tương phản **WCAG 2.2** giữa 2 token màu do user tự định nghĩa.
    pub fn audit_contrast(
        &self,
        fg_token: &str,
        bg_token: &str,
        level: WcagLevel,
    ) -> Option<(f64, bool)> {
        let fg = self.color(fg_token)?;
        let bg = self.color(bg_token)?;
        let ratio = contrast_ratio(fg, bg);
        Some((ratio, ratio >= level.min_ratio()))
    }

    /// Phân tích `StyleSheet` từ chuỗi JSON.
    pub fn from_json(src: &str) -> Result<Self, StyleSheetError> {
        let root: Value =
            serde_json::from_str(src).map_err(|e| StyleSheetError::Parse(e.to_string()))?;
        Self::from_json_value(&root)
    }

    /// Phân tích `StyleSheet` từ chuỗi TOML (hỗ trợ `[tokens]`, `[parts.<name>.base]`,
    /// `[parts.<name>.when."hover"]`, `[parts.<name>.when."hover+open"]`, chuỗi/số/bool/comment `#`).
    pub fn from_toml(src: &str) -> Result<Self, StyleSheetError> {
        let root = parse_toml_to_json(src)?;
        Self::from_json_value(&root)
    }

    /// Tự động đọc file `.json` hoặc `.toml` theo phần mở rộng.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, StyleSheetError> {
        let path = path.as_ref();
        let content = fs::read_to_string(path)
            .map_err(|e| StyleSheetError::Io(format!("{}: {e}", path.display())))?;
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext == "toml" {
            Self::from_toml(&content)
        } else {
            Self::from_json(&content)
        }
    }

    fn from_json_value(root: &Value) -> Result<Self, StyleSheetError> {
        let obj = root
            .as_object()
            .ok_or_else(|| StyleSheetError::Parse("Root StyleSheet phải là object".to_string()))?;

        let name = obj
            .get("name")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);

        let mut tokens = HashMap::new();
        if let Some(tok_obj) = obj.get("tokens").and_then(Value::as_object) {
            for (k, v) in tok_obj {
                let tv = parse_token_value(v)?;
                tokens.insert(k.clone(), tv);
            }
        }

        let mut parts = HashMap::new();
        if let Some(parts_obj) = obj.get("parts").and_then(Value::as_object) {
            for (part_name, part_val) in parts_obj {
                let p_obj = part_val.as_object().ok_or_else(|| {
                    StyleSheetError::Parse(format!("parts.{part_name} phải là object"))
                })?;

                let mut style = Style::new();
                if let Some(base_val) = p_obj.get("base") {
                    let base_box = parse_box_style(base_val, &tokens)?;
                    style = style.base(base_box);
                }
                if let Some(when_obj) = p_obj.get("when").and_then(Value::as_object) {
                    // Đảm bảo thứ tự xác định: đơn cờ trước, tổ hợp nhiều cờ sau, `disabled` cuối cùng.
                    let mut entries: Vec<(PartStateFlags, BoxStyle, u8)> = Vec::new();
                    for (flag_expr, box_val) in when_obj {
                        let flags = parse_state_flags(flag_expr)?;
                        let bstyle = parse_box_style(box_val, &tokens)?;
                        let priority = if flags.contains(PartStateFlags::DISABLED) {
                            200
                        } else {
                            flags.bits().count_ones() as u8
                        };
                        entries.push((flags, bstyle, priority));
                    }
                    entries.sort_by_key(|(flags, _, prio)| (*prio, flags.bits()));
                    for (flags, bstyle, _) in entries {
                        style = style.when(flags, bstyle);
                    }
                }
                parts.insert(part_name.clone(), style);
            }
        }

        Ok(Self {
            name,
            tokens,
            parts,
        })
    }
}

/// Trình nạp nóng (Live Hot-Reloader) cho file StyleSheet `.json` / `.toml` của user.
/// Phát hiện thay đổi bằng `modified` timestamp kết hợp băm nội dung (an toàn cả trên FS độ phân giải 1s).
#[derive(Debug, Clone)]
pub struct StyleHotReloader {
    path: PathBuf,
    sheet: StyleSheet,
    source: Option<String>,
    last_modified: Option<SystemTime>,
    last_content_hash: u64,
    reload_count: u64,
}

impl StyleHotReloader {
    pub fn new(path: impl Into<PathBuf>) -> Result<Self, StyleSheetError> {
        let path = path.into();
        let content = fs::read_to_string(&path)
            .map_err(|e| StyleSheetError::Io(format!("{}: {e}", path.display())))?;
        let sheet = parse_by_ext(&path, &content)?;
        let last_modified = fs::metadata(&path).and_then(|m| m.modified()).ok();
        let last_content_hash = fnv1a_bytes(content.as_bytes());
        Ok(Self {
            path,
            sheet,
            source: Some(content),
            last_modified,
            last_content_hash,
            reload_count: 0,
        })
    }

    pub fn sheet(&self) -> &StyleSheet {
        &self.sheet
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Text of the last source successfully loaded from a file.
    pub fn source(&self) -> Option<&str> {
        self.source.as_deref()
    }

    pub fn reload_count(&self) -> u64 {
        self.reload_count
    }

    /// Chuyển sang theo dõi & nạp một file theme/style khác ngay tại runtime!
    pub fn switch_file(&mut self, new_path: impl Into<PathBuf>) -> Result<(), StyleSheetError> {
        let next = Self::new(new_path)?;
        self.path = next.path;
        self.sheet = next.sheet;
        self.source = next.source;
        self.last_modified = next.last_modified;
        self.last_content_hash = next.last_content_hash;
        self.reload_count += 1;
        Ok(())
    }

    /// Thay `StyleSheet` đang dùng bằng một preset nhúng trong bộ nhớ (0 I/O — dùng cho
    /// `include_str!` theme presets hoặc app đã đóng gói).
    ///
    /// Đường dẫn đang theo dõi không đổi: nếu user sửa file trên đĩa thì `poll_reload()`
    /// vẫn nạp đè preset trong bộ nhớ như bình thường.
    pub fn switch_sheet(&mut self, sheet: StyleSheet) {
        self.sheet = sheet;
        self.source = None;
        self.reload_count += 1;
    }

    /// Kiểm tra xem file trên đĩa có đổi hay không.
    /// - `Ok(true)`: file đã thay đổi và nạp nóng thành công vào [`Self::sheet()`].
    /// - `Ok(false)`: nội dung không đổi.
    /// - `Err(e)`: file lỗi tạm thời (vd user đang gõ dở) -> **giữ nguyên `sheet` hợp lệ cũ!**
    pub fn poll_reload(&mut self) -> Result<bool, StyleSheetError> {
        let modified = fs::metadata(&self.path).and_then(|m| m.modified()).ok();
        let content = fs::read_to_string(&self.path)
            .map_err(|e| StyleSheetError::Io(format!("{}: {e}", self.path.display())))?;
        let hash = fnv1a_bytes(content.as_bytes());
        if hash == self.last_content_hash && modified == self.last_modified {
            return Ok(false);
        }
        let next_sheet = parse_by_ext(&self.path, &content)?;
        self.sheet = next_sheet;
        self.source = Some(content);
        self.last_modified = modified;
        self.last_content_hash = hash;
        self.reload_count += 1;
        Ok(true)
    }
}

fn parse_by_ext(path: &Path, content: &str) -> Result<StyleSheet, StyleSheetError> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext == "toml" {
        StyleSheet::from_toml(content)
    } else {
        StyleSheet::from_json(content)
    }
}

fn fnv1a_bytes(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

fn parse_token_value(v: &Value) -> Result<TokenValue, StyleSheetError> {
    match v {
        Value::Bool(b) => Ok(TokenValue::Bool(*b)),
        Value::Number(n) => n
            .as_f64()
            .map(|f| TokenValue::Number(f as f32))
            .ok_or_else(|| StyleSheetError::InvalidToken(format!("Số không hợp lệ: {n}"))),
        Value::String(s) => {
            if let Some(color) = parse_color_str(s) {
                Ok(TokenValue::Color(color))
            } else {
                Ok(TokenValue::Text(s.clone()))
            }
        }
        other => Err(StyleSheetError::InvalidToken(format!(
            "Kiểu token không hỗ trợ: {other}"
        ))),
    }
}

/// Phân tích chuỗi màu `#RGB`, `#RRGGBB`, `#RRGGBBAA`, `rgb(r,g,b)`, `rgba(r,g,b,a)`.
pub fn parse_color_str(s: &str) -> Option<Color> {
    let s = s.trim();
    if let Some(hex) = s.strip_prefix('#') {
        return match hex.len() {
            3 => {
                let r = u8::from_str_radix(&hex[0..1], 16).ok()? * 17;
                let g = u8::from_str_radix(&hex[1..2], 16).ok()? * 17;
                let b = u8::from_str_radix(&hex[2..3], 16).ok()? * 17;
                Some(Color::from_rgb8(r, g, b))
            }
            6 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                Some(Color::from_rgb8(r, g, b))
            }
            8 => {
                let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
                let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
                let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
                let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
                Some(Color::from_rgba8(r, g, b, a))
            }
            _ => None,
        };
    }

    if let Some(inner) = s.strip_prefix("rgba(").and_then(|x| x.strip_suffix(')')) {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() == 4 {
            let r: u8 = parts[0].parse().ok()?;
            let g: u8 = parts[1].parse().ok()?;
            let b: u8 = parts[2].parse().ok()?;
            let a_raw: f32 = parts[3].parse().ok()?;
            let a = if a_raw <= 1.0 && parts[3].contains('.') {
                (a_raw.clamp(0.0, 1.0) * 255.0).round() as u8
            } else {
                a_raw.clamp(0.0, 255.0).round() as u8
            };
            return Some(Color::from_rgba8(r, g, b, a));
        }
    }

    if let Some(inner) = s.strip_prefix("rgb(").and_then(|x| x.strip_suffix(')')) {
        let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
        if parts.len() == 3 {
            let r: u8 = parts[0].parse().ok()?;
            let g: u8 = parts[1].parse().ok()?;
            let b: u8 = parts[2].parse().ok()?;
            return Some(Color::from_rgb8(r, g, b));
        }
    }

    None
}

fn resolve_color(
    v: &Value,
    tokens: &HashMap<String, TokenValue>,
) -> Result<Color, StyleSheetError> {
    let s = v
        .as_str()
        .ok_or_else(|| StyleSheetError::InvalidToken(format!("Màu phải là chuỗi: {v}")))?;
    if let Some(tok) = s.strip_prefix('$') {
        return match tokens.get(tok) {
            Some(TokenValue::Color(c)) => Ok(*c),
            _ => Err(StyleSheetError::InvalidToken(format!(
                "Không tìm thấy token màu `{s}`"
            ))),
        };
    }
    parse_color_str(s)
        .ok_or_else(|| StyleSheetError::InvalidToken(format!("Định dạng màu không hợp lệ: `{s}`")))
}

fn resolve_f32(v: &Value, tokens: &HashMap<String, TokenValue>) -> Result<f32, StyleSheetError> {
    if let Some(n) = v.as_f64() {
        return Ok(n as f32);
    }
    if let Some(s) = v.as_str()
        && let Some(tok) = s.strip_prefix('$')
    {
        return match tokens.get(tok) {
            Some(TokenValue::Number(n)) => Ok(*n),
            _ => Err(StyleSheetError::InvalidToken(format!(
                "Không tìm thấy token số `{s}`"
            ))),
        };
    }
    Err(StyleSheetError::InvalidToken(format!(
        "Giá trị số không hợp lệ: {v}"
    )))
}

fn resolve_bool(v: &Value, tokens: &HashMap<String, TokenValue>) -> Result<bool, StyleSheetError> {
    if let Some(b) = v.as_bool() {
        return Ok(b);
    }
    if let Some(s) = v.as_str()
        && let Some(tok) = s.strip_prefix('$')
    {
        return match tokens.get(tok) {
            Some(TokenValue::Bool(b)) => Ok(*b),
            _ => Err(StyleSheetError::InvalidToken(format!(
                "Không tìm thấy token bool `{s}`"
            ))),
        };
    }
    Err(StyleSheetError::InvalidToken(format!(
        "Giá trị bool không hợp lệ: {v}"
    )))
}

fn parse_state_flags(expr: &str) -> Result<PartStateFlags, StyleSheetError> {
    let mut flags = PartStateFlags::NONE;
    for part in expr.split(['+', '|', ' ']).filter(|s| !s.is_empty()) {
        let single = match part.to_ascii_lowercase().as_str() {
            "hover" => PartStateFlags::HOVER,
            "pressed" | "active" => PartStateFlags::PRESSED,
            "focused" | "focus" => PartStateFlags::FOCUSED,
            "focus-visible" | "focus_visible" => PartStateFlags::FOCUS_VISIBLE,
            "open" => PartStateFlags::OPEN,
            "checked" | "on" => PartStateFlags::CHECKED,
            "indeterminate" => PartStateFlags::INDETERMINATE,
            "selected" => PartStateFlags::SELECTED,
            "highlighted" => PartStateFlags::HIGHLIGHTED,
            "disabled" => PartStateFlags::DISABLED,
            "invalid" => PartStateFlags::INVALID,
            "read-only" | "read_only" | "readonly" => PartStateFlags::READ_ONLY,
            other => {
                return Err(StyleSheetError::Parse(format!(
                    "Trạng thái PartState không hợp lệ: `{other}`"
                )));
            }
        };
        flags |= single;
    }
    if flags.is_empty() {
        return Err(StyleSheetError::Parse(format!(
            "Biểu thức trạng thái rỗng: `{expr}`"
        )));
    }
    Ok(flags)
}

fn parse_box_style(
    val: &Value,
    tokens: &HashMap<String, TokenValue>,
) -> Result<BoxStyle, StyleSheetError> {
    let obj = val
        .as_object()
        .ok_or_else(|| StyleSheetError::Parse("BoxStyle phải là object".to_string()))?;

    let mut b = BoxStyle::new();

    if let Some(bg) = obj.get("bg") {
        if let Some(grad) = bg.as_object() {
            let angle_deg = grad
                .get("angle_deg")
                .map(|v| resolve_f32(v, tokens))
                .transpose()?
                .unwrap_or(0.0);
            let start = resolve_color(
                grad.get("start").ok_or_else(|| {
                    StyleSheetError::Parse("bg gradient thiếu trường `start`".to_string())
                })?,
                tokens,
            )?;
            let end = resolve_color(
                grad.get("end").ok_or_else(|| {
                    StyleSheetError::Parse("bg gradient thiếu trường `end`".to_string())
                })?,
                tokens,
            )?;
            b = b.linear_gradient(angle_deg.to_radians(), start, end);
        } else {
            b = b.bg(resolve_color(bg, tokens)?);
        }
    }

    if let Some(bw) = obj.get("border_width") {
        b.border_width = Some(resolve_f32(bw, tokens)?);
    }
    if let Some(bc) = obj.get("border_color") {
        b.border_color = Some(resolve_color(bc, tokens)?);
    }
    if let Some(r) = obj.get("radius") {
        b.radius = Some(resolve_f32(r, tokens)?);
    }

    if let Some(sc) = obj.get("shadow_color") {
        let color = resolve_color(sc, tokens)?;
        let blur = obj
            .get("shadow_blur")
            .map(|v| resolve_f32(v, tokens))
            .transpose()?
            .unwrap_or(8.0);
        let ox = obj
            .get("shadow_x")
            .map(|v| resolve_f32(v, tokens))
            .transpose()?
            .unwrap_or(0.0);
        let oy = obj
            .get("shadow_y")
            .map(|v| resolve_f32(v, tokens))
            .transpose()?
            .unwrap_or(4.0);
        b = b.shadow(blur, ox, oy, color);
    }

    if let Some(bb) = obj.get("backdrop_blur") {
        let blur_radius = resolve_f32(bb, tokens)?;
        let tint = obj
            .get("backdrop_tint")
            .map(|v| resolve_color(v, tokens))
            .transpose()?
            .unwrap_or(Color::TRANSPARENT);
        b = b.backdrop_blur(blur_radius, tint);
    }

    if let Some(rc) = obj.get("focus_ring_color") {
        b.focus_ring_color = Some(resolve_color(rc, tokens)?);
    }
    if let Some(rw) = obj.get("focus_ring_width") {
        b.focus_ring_width = Some(resolve_f32(rw, tokens)?);
    }
    if let Some(ro) = obj.get("focus_ring_offset") {
        b.focus_ring_offset = Some(resolve_f32(ro, tokens)?);
    }

    if let Some(tc) = obj.get("text_color") {
        let c = resolve_color(tc, tokens)?;
        b.text_color = Some((c.r, c.g, c.b));
    }
    if let Some(fs) = obj.get("font_size") {
        b.font_size = Some(resolve_f32(fs, tokens)?);
    }
    if let Some(fb) = obj.get("font_bold") {
        b.font_bold = Some(resolve_bool(fb, tokens)?);
    }
    if let Some(fw) = obj.get("font_weight") {
        let w = resolve_f32(fw, tokens)?.round().clamp(100.0, 900.0) as u16;
        b.font_weight = Some(w);
    }
    if let Some(fi) = obj.get("font_italic") {
        b.font_italic = Some(resolve_bool(fi, tokens)?);
    }
    if let Some(ff) = obj.get("font_family").and_then(Value::as_str) {
        b.font_family = Some(match ff.to_ascii_lowercase().as_str() {
            "sans" | "sans-serif" => FontFamily::SansSerif,
            "serif" => FontFamily::Serif,
            "mono" | "monospace" => FontFamily::Monospace,
            other => {
                return Err(StyleSheetError::Parse(format!(
                    "font_family không hợp lệ: `{other}`"
                )));
            }
        });
    }
    if let Some(tu) = obj.get("text_underline") {
        b.text_underline = Some(resolve_bool(tu, tokens)?);
    }
    if let Some(ts) = obj.get("text_strikethrough") {
        b.text_strikethrough = Some(resolve_bool(ts, tokens)?);
    }
    if let Some(to) = obj.get("text_overflow").and_then(Value::as_str) {
        b.text_overflow = Some(match to.to_ascii_lowercase().as_str() {
            "clip" => TextOverflow::Clip,
            "ellipsis" => TextOverflow::Ellipsis,
            other => {
                return Err(StyleSheetError::Parse(format!(
                    "text_overflow không hợp lệ: `{other}`"
                )));
            }
        });
    }
    if let Some(sp) = obj.get("subpixel").and_then(Value::as_str) {
        b.subpixel = Some(match sp.to_ascii_lowercase().as_str() {
            "none" => SubpixelMode::None,
            "rgb" => SubpixelMode::Rgb,
            "bgr" => SubpixelMode::Bgr,
            other => {
                return Err(StyleSheetError::Parse(format!(
                    "subpixel không hợp lệ: `{other}`"
                )));
            }
        });
    }
    if let Some(ta) = obj.get("text_align").and_then(Value::as_str) {
        b.text_align = Some(match ta.to_ascii_lowercase().as_str() {
            "left" => TextAlign::Left,
            "center" => TextAlign::Center,
            "right" => TextAlign::Right,
            "justify" => TextAlign::Justify,
            other => {
                return Err(StyleSheetError::Parse(format!(
                    "text_align không hợp lệ: `{other}`"
                )));
            }
        });
    }
    if let Some(cr) = obj.get("clip_rounded") {
        b.clip_rounded = Some(resolve_bool(cr, tokens)?);
    }

    Ok(b)
}

// ============================================================================
// Parser TOML nội bộ siêu nhẹ (0 dependencies ngoài, hỗ trợ table lồng nhau)
// ============================================================================

fn parse_toml_to_json(src: &str) -> Result<Value, StyleSheetError> {
    let mut root = serde_json::Map::new();
    let mut current_path: Vec<String> = Vec::new();

    for (line_idx, raw_line) in src.lines().enumerate() {
        let line = strip_toml_comment(raw_line).trim();
        if line.is_empty() {
            continue;
        }

        if let Some(header) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            current_path = parse_toml_path(header.trim(), line_idx + 1)?;
            ensure_object_at(&mut root, &current_path);
            continue;
        }

        let Some((k_raw, v_raw)) = line.split_once('=') else {
            return Err(StyleSheetError::Parse(format!(
                "TOML dòng {}: thiếu dấu `=` trong `{line}`",
                line_idx + 1
            )));
        };
        let key = parse_toml_key_segment(k_raw.trim(), line_idx + 1)?;
        let val = parse_toml_scalar(v_raw.trim(), line_idx + 1)?;
        let target = ensure_object_at(&mut root, &current_path);
        target.insert(key, val);
    }

    Ok(Value::Object(root))
}

fn strip_toml_comment(line: &str) -> &str {
    let mut in_quote = false;
    let mut escaped = false;
    for (i, ch) in line.char_indices() {
        if in_quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_quote = false;
            }
        } else if ch == '"' {
            in_quote = true;
        } else if ch == '#' {
            return &line[..i];
        }
    }
    line
}

fn parse_toml_path(header: &str, line_no: usize) -> Result<Vec<String>, StyleSheetError> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quote = false;
    for ch in header.chars() {
        match ch {
            '"' => in_quote = !in_quote,
            '.' if !in_quote => {
                let seg = cur.trim().to_string();
                if seg.is_empty() {
                    return Err(StyleSheetError::Parse(format!(
                        "TOML dòng {line_no}: header section rỗng"
                    )));
                }
                out.push(seg);
                cur.clear();
            }
            other => cur.push(other),
        }
    }
    if in_quote {
        return Err(StyleSheetError::Parse(format!(
            "TOML dòng {line_no}: thiếu dấu đóng ngoặc kép trong section"
        )));
    }
    let last = cur.trim().to_string();
    if last.is_empty() {
        return Err(StyleSheetError::Parse(format!(
            "TOML dòng {line_no}: header section rỗng"
        )));
    }
    out.push(last);
    Ok(out)
}

fn parse_toml_key_segment(raw: &str, line_no: usize) -> Result<String, StyleSheetError> {
    if raw.is_empty() {
        return Err(StyleSheetError::Parse(format!(
            "TOML dòng {line_no}: key rỗng"
        )));
    }
    if let Some(inner) = raw.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        return Ok(inner.to_string());
    }
    Ok(raw.to_string())
}

fn parse_toml_scalar(raw: &str, line_no: usize) -> Result<Value, StyleSheetError> {
    if raw.starts_with('"') && raw.ends_with('"') && raw.len() >= 2 {
        return serde_json::from_str::<String>(raw)
            .map(Value::String)
            .map_err(|e| StyleSheetError::Parse(format!("TOML dòng {line_no}: chuỗi lỗi: {e}")));
    }
    if raw == "true" {
        return Ok(Value::Bool(true));
    }
    if raw == "false" {
        return Ok(Value::Bool(false));
    }
    if let Ok(i) = raw.parse::<i64>() {
        return Ok(Value::Number(i.into()));
    }
    if let Ok(f) = raw.parse::<f64>()
        && let Some(n) = serde_json::Number::from_f64(f)
    {
        return Ok(Value::Number(n));
    }
    Err(StyleSheetError::Parse(format!(
        "TOML dòng {line_no}: giá trị không hợp lệ `{raw}`"
    )))
}

fn ensure_object_at<'a>(
    root: &'a mut serde_json::Map<String, Value>,
    path: &[String],
) -> &'a mut serde_json::Map<String, Value> {
    let mut cur = root;
    for seg in path {
        let entry = cur
            .entry(seg.clone())
            .or_insert_with(|| Value::Object(serde_json::Map::new()));
        if !entry.is_object() {
            *entry = Value::Object(serde_json::Map::new());
        }
        cur = entry.as_object_mut().expect("object guaranteed");
    }
    cur
}
