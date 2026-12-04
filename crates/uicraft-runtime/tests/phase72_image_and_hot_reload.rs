//! Kiểm chứng toàn diện **Wave 7 — Pha 7.2**:
//! 1. **Image / RGBA / Icon Texture Atlas** (`ImageData`, `ImageId`, `PaintCx::draw_image/draw_icon`):
//!    - Content-addressed hashing `ImageId` + `from_alpha_mask`.
//!    - **100.00% Pixel-Exact Partial Damage** trên cả **CPU (`SoftwareRenderer`)** lẫn **GPU (`GpuOffscreenRenderer`)**!
//! 2. **Live Token / StyleSheet Hot-Reload** (`StyleSheet::from_json`, `from_toml`, `StyleHotReloader`):
//!    - `$token` resolution, compound state flags (`hover+open`, `focus-visible`, `disabled`), WCAG 2.2 `audit_contrast`.
//!    - Live reload từ đĩa + tự bảo vệ giữ nguyên bản hợp lệ gần nhất khi file lỗi cú pháp!

use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use uicraft_behaviors::{Rect, Size};
use uicraft_runtime::{
    Background, Color, DamageReport, DamageTracker, ImageData, PaintCx, PartState, PartStateFlags,
    Scene, StyleHotReloader, StyleSheet, TextEngine, WcagLevel, parse_color_str,
};

fn make_gradient_avatar(size: u32) -> ImageData {
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let r = ((x * 255) / size.max(1)) as u8;
            let g = ((y * 255) / size.max(1)) as u8;
            let b = 220u8;
            rgba.extend_from_slice(&[r, g, b, 255]);
        }
    }
    ImageData::from_rgba8(size, size, rgba).expect("avatar RGBA8")
}

fn make_plus_icon(size: u32) -> ImageData {
    let mut alpha = vec![0u8; (size * size) as usize];
    let mid = size / 2;
    let thick = (size / 6).max(1);
    for y in 0..size {
        for x in 0..size {
            let in_v = x.abs_diff(mid) <= thick && y >= 2 && y + 2 < size;
            let in_h = y.abs_diff(mid) <= thick && x >= 2 && x + 2 < size;
            if in_v || in_h {
                alpha[(y * size + x) as usize] = 255;
            }
        }
    }
    ImageData::from_alpha_mask(size, size, &alpha).expect("plus icon mask")
}

#[test]
fn image_data_content_hashing_and_alpha_mask() {
    let a1 = make_gradient_avatar(16);
    let a2 = make_gradient_avatar(16);
    assert_eq!(a1.id(), a2.id(), "Cùng nội dung pixel phải ra cùng ImageId");
    assert_eq!(a1, a2);

    let mut mutated = a1.rgba().to_vec();
    mutated[0] ^= 0xFF;
    let a3 = ImageData::from_rgba8(16, 16, mutated).unwrap();
    assert_ne!(a1.id(), a3.id(), "Đổi 1 byte pixel phải sinh ImageId mới");

    assert!(ImageData::from_rgba8(0, 10, Vec::new()).is_none());
    assert!(ImageData::from_rgba8(4, 4, vec![0u8; 10]).is_none());

    let icon = ImageData::from_alpha_mask(2, 2, &[0, 128, 255, 64]).unwrap();
    assert_eq!(
        icon.rgba(),
        &[
            255, 255, 255, 0, // px 0
            255, 255, 255, 128, // px 1
            255, 255, 255, 255, // px 2
            255, 255, 255, 64, // px 3
        ]
    );
}

fn build_image_and_icon_scene(avatar: &ImageData, icon: &ImageData, icon_hovered: bool) -> Scene {
    let mut scene = Scene::new();
    let mut cx = PaintCx::new(
        Size {
            width: 320.0,
            height: 180.0,
        },
        &mut scene,
    );
    cx.clear(15, 23, 42);

    // Avatar RGBA8 bo góc tròn 16px (đứng yên giữa 2 frame!)
    cx.draw_image(
        Rect {
            x: 24.0,
            y: 32.0,
            width: 64.0,
            height: 64.0,
        },
        avatar.clone(),
        16.0,
        Color::from_rgb8(255, 255, 255),
    );

    // Icon đơn sắc đổi màu tint khi hover (chỉ vùng bên phải bị Partial Damage!)
    let icon_color = if icon_hovered {
        Color::from_rgb8(56, 189, 248)
    } else {
        Color::from_rgb8(248, 250, 252)
    };
    cx.draw_icon(
        Rect {
            x: 200.0,
            y: 44.0,
            width: 40.0,
            height: 40.0,
        },
        icon.clone(),
        icon_color,
    );

    scene
}

#[cfg(feature = "software")]
#[test]
fn image_and_icon_partial_damage_pixel_exact_on_cpu() {
    let avatar = make_gradient_avatar(32);
    let icon = make_plus_icon(24);
    let mut tracker = DamageTracker::new();
    let mut text_p = TextEngine::new();
    let mut text_f = TextEngine::new();
    let mut sw_partial = uicraft_runtime::SoftwareRenderer::new(320, 180).unwrap();
    let mut sw_full = uicraft_runtime::SoftwareRenderer::new(320, 180).unwrap();

    let s1 = build_image_and_icon_scene(&avatar, &icon, false);
    let d1 = tracker.diff_and_commit(&s1, 320, 180, 1.0);
    sw_partial.render_scene_damaged(&s1, &d1, &mut text_p, 1.0);

    let s2 = build_image_and_icon_scene(&avatar, &icon, true);
    let d2 = tracker.diff_and_commit(&s2, 320, 180, 1.0);
    assert!(
        matches!(d2, DamageReport::Partial(_)),
        "Đổi màu tint icon phải kích hoạt Partial Damage, thực tế={d2:?}"
    );
    sw_partial.render_scene_damaged(&s2, &d2, &mut text_p, 1.0);
    sw_full.render_scene(&s2, &mut text_f, 1.0);

    assert_eq!(
        sw_partial.pixmap().data(),
        sw_full.pixmap().data(),
        "CPU Partial Damage với DrawImage & DrawIcon phải khớp 100.00% bit-for-bit!"
    );

    // Xác minh tâm dấu cộng icon (x=220, y=64) thực sự mang màu cyan (56, 189, 248)
    let center_idx = ((64 * 320 + 220) * 4) as usize;
    let px = &sw_partial.pixmap().data()[center_idx..center_idx + 4];
    assert_eq!(px, &[56, 189, 248, 255]);
}

#[cfg(feature = "gpu")]
#[test]
fn image_and_icon_partial_damage_pixel_exact_on_gpu() {
    let Ok(mut gpu_partial) = uicraft_runtime::GpuOffscreenRenderer::try_new(320, 180) else {
        eprintln!("[skip] Không có adapter GPU khả dụng.");
        return;
    };
    let mut gpu_full = uicraft_runtime::GpuOffscreenRenderer::try_new(320, 180).unwrap();
    let avatar = make_gradient_avatar(32);
    let icon = make_plus_icon(24);
    let mut tracker = DamageTracker::new();
    let mut text_p = TextEngine::new();
    let mut text_f = TextEngine::new();

    let s1 = build_image_and_icon_scene(&avatar, &icon, false);
    let d1 = tracker.diff_and_commit(&s1, 320, 180, 1.0);
    gpu_partial.render_scene_damaged(&s1, &d1, &mut text_p, 1.0);

    let s2 = build_image_and_icon_scene(&avatar, &icon, true);
    let d2 = tracker.diff_and_commit(&s2, 320, 180, 1.0);
    assert!(matches!(d2, DamageReport::Partial(_)));
    gpu_partial.render_scene_damaged(&s2, &d2, &mut text_p, 1.0);
    gpu_full.render_scene(&s2, &mut text_f, 1.0);

    let px_p = gpu_partial.readback_rgba();
    let px_f = gpu_full.readback_rgba();
    assert_eq!(
        px_p, px_f,
        "GPU Partial Damage với Rgba8Unorm ImageAtlas phải khớp 100.00% bit-for-bit!"
    );

    // Tâm icon trên GPU cũng phải mang màu cyan (56, 189, 248)
    let center_idx = ((64 * 320 + 220) * 4) as usize;
    let px = &px_p[center_idx..center_idx + 4];
    assert_eq!(px, &[56, 189, 248, 255]);
}

#[test]
fn stylesheet_json_and_toml_token_resolution_and_wcag() {
    assert_eq!(parse_color_str("#0f8"), Some(Color::from_rgb8(0, 255, 136)));
    assert_eq!(
        parse_color_str("#1e293b80"),
        Some(Color::from_rgba8(30, 41, 59, 128))
    );
    assert_eq!(
        parse_color_str("rgba(10, 20, 30, 0.5)"),
        Some(Color::from_rgba8(10, 20, 30, 128))
    );

    let json = r##"{
        "name": "Custom User Theme",
        "tokens": {
            "bg": "#0f172a",
            "fg": "#f8fafc",
            "accent": "#2563eb",
            "radius_md": 10
        },
        "parts": {
            "button": {
                "base": {
                    "bg": "$accent",
                    "radius": "$radius_md",
                    "text_color": "$fg",
                    "font_size": 14,
                    "font_bold": true
                },
                "when": {
                    "hover+open": { "bg": "#1d4ed8" },
                    "focus-visible": {
                        "focus_ring_width": 2,
                        "focus_ring_offset": 3,
                        "focus_ring_color": "#38bdf8"
                    }
                }
            }
        }
    }"##;

    let sheet_json = StyleSheet::from_json(json).expect("JSON parse");
    assert_eq!(sheet_json.name(), Some("Custom User Theme"));
    let (ratio, pass_aaa) = sheet_json
        .audit_contrast("fg", "bg", WcagLevel::AaaNormal)
        .expect("contrast tokens");
    assert!(ratio > 15.0 && pass_aaa);

    let toml = r##"
name = "Editorial TOML"

[tokens]
bg = "#faf7f2"
fg = "#1c1917"
accent = "#b45309"
radius_md = 6

[parts.button.base]
bg = "$accent"
radius = "$radius_md"
text_color = "#ffffff"
font_size = 14
font_bold = true

[parts.button.when."hover+open"]
bg = "#92400e"

[parts.button.when.focus-visible]
focus_ring_width = 2
focus_ring_offset = 2
focus_ring_color = "#0284c7"
"##;

    let sheet_toml = StyleSheet::from_toml(toml).expect("TOML parse");
    assert_eq!(sheet_toml.name(), Some("Editorial TOML"));
    let btn_style = sheet_toml.style("button");
    let resolved = btn_style.resolve(
        &PartState::new()
            .with_flag(PartStateFlags::HOVER, true)
            .with_flag(PartStateFlags::OPEN, true)
            .with_flag(PartStateFlags::FOCUS_VISIBLE, true),
    );
    assert_eq!(
        resolved.background,
        Some(Background::Solid(Color::from_rgb8(146, 64, 14)))
    );
    assert_eq!(resolved.radius, Some(6.0));
    assert_eq!(resolved.focus_ring_width, Some(2.0));
}

#[test]
fn style_hot_reloader_live_updates_and_preserves_last_good_on_error() {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("uicraft_runtime_hot_reload_{stamp}"));
    fs::create_dir_all(&dir).unwrap();
    let toml_path = dir.join("user_theme.toml");
    let json_path = dir.join("alt_theme.json");

    fs::write(
        &toml_path,
        r##"
name = "v1"
[tokens]
accent = "#2563eb"
[parts.button.base]
bg = "$accent"
"##,
    )
    .unwrap();

    let mut reloader = StyleHotReloader::new(&toml_path).expect("load v1");
    assert_eq!(reloader.sheet().name(), Some("v1"));
    assert_eq!(
        reloader.source(),
        Some(fs::read_to_string(&toml_path).unwrap().as_str())
    );
    assert_eq!(
        reloader.sheet().color("accent"),
        Some(Color::from_rgb8(37, 99, 235))
    );
    assert!(!reloader.poll_reload().unwrap());

    // 1. User sửa file trực tiếp trên đĩa -> hot-reload tức thì!
    fs::write(
        &toml_path,
        r##"
name = "v2"
[tokens]
accent = "#10b981"
[parts.button.base]
bg = "$accent"
"##,
    )
    .unwrap();
    assert!(reloader.poll_reload().unwrap());
    assert_eq!(reloader.reload_count(), 1);
    assert_eq!(reloader.sheet().name(), Some("v2"));
    let loaded_source = fs::read_to_string(&toml_path).unwrap();
    assert_eq!(reloader.source(), Some(loaded_source.as_str()));
    assert_eq!(
        reloader.sheet().color("accent"),
        Some(Color::from_rgb8(16, 185, 129))
    );

    // 2. User đang gõ dở gây lỗi cú pháp -> trả Err nhưng GIỮ NGUYÊN bản v2 hợp lệ!
    fs::write(&toml_path, "this is broken toml without equals").unwrap();
    assert!(reloader.poll_reload().is_err());
    assert_eq!(reloader.sheet().name(), Some("v2"));
    assert_eq!(reloader.source(), Some(loaded_source.as_str()));
    assert_eq!(
        reloader.sheet().color("accent"),
        Some(Color::from_rgb8(16, 185, 129))
    );

    // 3. Chuyển sang file JSON hoàn toàn khác bằng `switch_file`
    fs::write(
        &json_path,
        r##"{ "name": "v3-json", "tokens": { "accent": "#f43f5e" } }"##,
    )
    .unwrap();
    reloader.switch_file(&json_path).expect("switch to json");
    assert_eq!(reloader.sheet().name(), Some("v3-json"));
    assert_eq!(
        reloader.source(),
        Some(fs::read_to_string(&json_path).unwrap().as_str())
    );
    assert_eq!(
        reloader.sheet().color("accent"),
        Some(Color::from_rgb8(244, 63, 94))
    );

    let _ = fs::remove_dir_all(&dir);
}
