//! Software Backend (`tiny-skia` + `softbuffer`) với **Exact Pixel Damage & Scroll Blit**:
//! - Reuse the pixel allocation between frames and preserve overlapping pixels on resize.
//! - `render_scene_damaged`: chỉ xóa & vẽ lại các lệnh giao với [`DamageRect`] (đúng thứ tự Z-order),
//!   đảm bảo khớp **100% từng pixel** với Full Redraw nhưng tránh vẽ thừa phần đứng yên.
//! - `scroll_blit_vertical`: dịch trực tiếp khối pixel cũ khi cuộn và trả về dải mép mới lộ ra.

use tiny_skia::{
    FillRule, FilterQuality, GradientStop, IntSize, LinearGradient, Mask, Paint, Path, PathBuilder,
    Pattern, Pixmap, PixmapMut, Point as SkiaPoint, RadialGradient, Rect as SkiaRect, SpreadMode,
    Transform,
};
use uicraft_behaviors::Rect;

use crate::damage::{DamageRect, DamageReport, cmd_visual_bounds, text_visual_bounds};
use crate::image::ImageData;
use crate::raster::{RasterClip, RasterRoundedRect, snap_text_clip};
use crate::scene::{Color, DrawCmd, Scene, intersect_clip};
use crate::text::TextEngine;

pub struct SoftwareRenderer {
    pixmap: Pixmap,
    /// Bộ đệm sub-tile tái sử dụng cho Partial Damage Rendering:
    /// giúp vẽ đúng vùng `DamageRect` vào tile nhỏ vừa khít L1/L2 cache, không tạo full-screen Mask
    /// và dùng đúng 100% pipeline rasterize như Full Redraw (khớp bit-for-bit từng pixel!).
    scratch_tile: Vec<u8>,
    /// Ngăn xếp vùng cắt tái sử dụng giữa các frame (tránh cấp phát `Vec` mỗi khung hình).
    clip_stack: Vec<RasterClip>,
}

impl SoftwareRenderer {
    pub fn new(physical_width: u32, physical_height: u32) -> Option<Self> {
        let pixmap = Pixmap::new(physical_width.max(1), physical_height.max(1))?;
        Some(Self {
            pixmap,
            scratch_tile: Vec::new(),
            clip_stack: Vec::with_capacity(16),
        })
    }

    pub fn resize(&mut self, physical_width: u32, physical_height: u32) {
        self.resize_pixels(physical_width, physical_height, false);
    }

    /// Resize while retaining pixels in the overlap with the previous viewport.
    /// Newly exposed pixels are transparent until the caller draws them.
    pub fn resize_preserving_pixels(&mut self, width: u32, height: u32) -> bool {
        self.resize_pixels(width, height, true)
    }

    pub(crate) fn resize_pixels(&mut self, width: u32, height: u32, preserve: bool) -> bool {
        let width = width.max(1);
        let height = height.max(1);
        let old_size = IntSize::from_wh(self.pixmap.width(), self.pixmap.height())
            .expect("current pixmap dimensions");
        if (width, height) == (old_size.width(), old_size.height()) {
            return true;
        }
        let Some(size) = IntSize::from_wh(width, height) else {
            return false;
        };
        // tiny-skia pixmaps require a tightly packed stride that fits in i32.
        let Some(stride) = i32::try_from(width).ok().and_then(|w| w.checked_mul(4)) else {
            return false;
        };
        let stride = stride as usize;
        let Some(len) = stride.checked_mul(height as usize) else {
            return false;
        };
        let previous = std::mem::replace(&mut self.pixmap, Pixmap::new(1, 1).expect("valid size"));
        let mut pixels = previous.take();
        if pixels
            .try_reserve(len.saturating_sub(pixels.len()))
            .is_err()
        {
            self.pixmap = Pixmap::from_vec(pixels, old_size).expect("original pixmap");
            return false;
        }

        if preserve {
            pixels.resize(pixels.len().max(len), 0);
            let old_stride = old_size.width() as usize * 4;
            let shared_rows = old_size.height().min(height) as usize;
            let shared_bytes = stride.min(old_stride);
            if stride > old_stride {
                for row in (0..shared_rows).rev() {
                    let src = row * old_stride;
                    let dst = row * stride;
                    pixels.copy_within(src..src + shared_bytes, dst);
                    pixels[dst + shared_bytes..dst + stride].fill(0);
                }
            } else if stride < old_stride {
                for row in 1..shared_rows {
                    let src = row * old_stride;
                    pixels.copy_within(src..src + shared_bytes, row * stride);
                }
            }
            pixels[shared_rows * stride..len].fill(0);
            pixels.truncate(len);
        } else {
            pixels.clear();
            pixels.resize(len, 0);
        }

        self.pixmap = Pixmap::from_vec(pixels, size).expect("validated pixmap dimensions");
        true
    }

    pub fn pixmap(&self) -> &Pixmap {
        &self.pixmap
    }

    /// Chụp khung hình hiện tại thành ảnh PNG RGBA8 hợp lệ (thuần Rust, 0 dependency).
    pub fn encode_png(&self) -> Option<Vec<u8>> {
        crate::png::encode_png_premultiplied_rgba(
            self.pixmap.width(),
            self.pixmap.height(),
            self.pixmap.data(),
        )
    }

    /// Thực thi toàn bộ [`Scene`] lên `Pixmap` hiện tại (Full Redraw).
    pub fn render_scene(&mut self, scene: &Scene, text_engine: &mut TextEngine, scale: f64) {
        let _ = self.render_scene_damaged(scene, &DamageReport::Full, text_engine, scale);
    }

    /// Thực thi [`Scene`] theo [`DamageReport`] — chỉ vẽ đúng pixel trong các [`DamageRect`].
    /// Trả về tổng số lệnh đồ họa thực tế đã thực thi (0 nếu `DamageReport::None`).
    pub fn render_scene_damaged(
        &mut self,
        scene: &Scene,
        damage: &DamageReport,
        text_engine: &mut TextEngine,
        scale: f64,
    ) -> usize {
        match damage {
            DamageReport::None => 0,
            DamageReport::Full => {
                let pw = self.pixmap.width();
                let ph = self.pixmap.height();
                let full = DamageRect::new(0, 0, pw, ph);
                self.render_region(scene, full, true, text_engine, scale)
            }
            DamageReport::Partial(rects) => {
                let mut total_executed = 0;
                for &dmg in rects {
                    total_executed += self.render_region(scene, dmg, false, text_engine, scale);
                }
                total_executed
            }
        }
    }

    /// Vẽ lại 1 vùng `region` (đúng Z-order 100%):
    /// - Nếu `is_full_frame`: vẽ trực tiếp lên `self.pixmap`.
    /// - Nếu partial: vẽ vào `scratch_tile` đúng kích thước `region.width × region.height`
    ///   (dịch tọa độ nguyên `(-region.x, -region.y)` để tránh tạo full-screen Mask và khớp
    ///   **100.00% bit-for-bit** với Full Redraw), sau đó blit gọn vào `self.pixmap`.
    fn render_region(
        &mut self,
        scene: &Scene,
        region: DamageRect,
        is_full_frame: bool,
        text_engine: &mut TextEngine,
        scale: f64,
    ) -> usize {
        let pw = self.pixmap.width();
        let ph = self.pixmap.height();
        let x0 = region.x.min(pw);
        let y0 = region.y.min(ph);
        let x1 = region.right().min(pw);
        let y1 = region.bottom().min(ph);
        if x0 >= x1 || y0 >= y1 {
            return 0;
        }
        let clamped = DamageRect::new(x0, y0, x1 - x0, y1 - y0);

        if is_full_frame {
            let mut target = self.pixmap.as_mut();
            return render_into_pixmap(
                &mut target,
                scene,
                clamped,
                pw,
                ph,
                true,
                text_engine,
                scale,
                &mut self.clip_stack,
            );
        }

        let blur_pad = max_backdrop_blur_pad(scene, scale as f32);
        let tile_x0 = clamped.x.saturating_sub(blur_pad);
        let tile_y0 = clamped.y.saturating_sub(blur_pad);
        let tile_x1 = clamped.right().saturating_add(blur_pad).min(pw);
        let tile_y1 = clamped.bottom().saturating_add(blur_pad).min(ph);
        let tile_rect = DamageRect::new(tile_x0, tile_y0, tile_x1 - tile_x0, tile_y1 - tile_y0);

        let byte_len = (tile_rect.width as usize) * (tile_rect.height as usize) * 4;
        if self.scratch_tile.len() < byte_len {
            self.scratch_tile.resize(byte_len, 0);
        }

        // Chép trước nội dung cũ của vùng `tile_rect` phòng trường hợp Scene không có `DrawCmd::Clear`.
        if find_clear_color(scene).is_none() || blur_pad > 0 {
            let src = self.pixmap.data();
            let stride = (pw as usize) * 4;
            let row_bytes = (tile_rect.width as usize) * 4;
            for dy in 0..(tile_rect.height as usize) {
                let s0 = ((tile_y0 as usize) + dy) * stride + (tile_x0 as usize) * 4;
                let d0 = dy * row_bytes;
                self.scratch_tile[d0..d0 + row_bytes].copy_from_slice(&src[s0..s0 + row_bytes]);
            }
        }

        let Some(mut tile) = PixmapMut::from_bytes(
            &mut self.scratch_tile[..byte_len],
            tile_rect.width,
            tile_rect.height,
        ) else {
            return 0;
        };

        let executed = render_into_pixmap(
            &mut tile,
            scene,
            tile_rect,
            pw,
            ph,
            false,
            text_engine,
            scale,
            &mut self.clip_stack,
        );

        // Blit ngược đúng vùng `clamped` vào `self.pixmap`.
        let dst = self.pixmap.data_mut();
        let stride = (pw as usize) * 4;
        let tile_stride = (tile_rect.width as usize) * 4;
        let row_bytes = (clamped.width as usize) * 4;
        let pad_x = (x0 - tile_x0) as usize;
        let pad_y = (y0 - tile_y0) as usize;
        for dy in 0..(clamped.height as usize) {
            let s0 = (pad_y + dy) * tile_stride + pad_x * 4;
            let d0 = ((y0 as usize) + dy) * stride + (x0 as usize) * 4;
            dst[d0..d0 + row_bytes].copy_from_slice(&self.scratch_tile[s0..s0 + row_bytes]);
        }

        executed
    }

    /// **Scroll Blit**: dịch trực tiếp khối pixel cũ theo trục dọc `delta_y` (dương = nội dung đi xuống,
    /// âm = nội dung đi lên) trong `region` mà không phải vẽ lại phần còn nằm trên màn hình.
    /// Trả về đúng dải `DamageRect` mới lộ ra ở mép cần vẽ bổ sung!
    pub fn scroll_blit_vertical(&mut self, region: DamageRect, delta_y: i32) -> Option<DamageRect> {
        let pw = self.pixmap.width() as usize;
        let ph = self.pixmap.height() as usize;
        let x0 = (region.x as usize).min(pw);
        let x1 = (region.right() as usize).min(pw);
        let y0 = (region.y as usize).min(ph);
        let y1 = (region.bottom() as usize).min(ph);
        if x0 >= x1 || y0 >= y1 || delta_y == 0 {
            return None;
        }
        let h = y1 - y0;
        let shift = delta_y.unsigned_abs() as usize;
        if shift >= h {
            return Some(DamageRect::new(
                x0 as u32,
                y0 as u32,
                (x1 - x0) as u32,
                h as u32,
            ));
        }

        let row_bytes = (x1 - x0) * 4;
        let stride = pw * 4;
        let data = self.pixmap.data_mut();

        if delta_y < 0 {
            // Nội dung cuộn lên trên (y tăng -> copy từ trên xuống dưới).
            for y in y0..(y1 - shift) {
                let src = (y + shift) * stride + x0 * 4;
                let dst = y * stride + x0 * 4;
                data.copy_within(src..src + row_bytes, dst);
            }
            Some(DamageRect::new(
                x0 as u32,
                (y1 - shift) as u32,
                (x1 - x0) as u32,
                shift as u32,
            ))
        } else {
            // Nội dung cuộn xuống dưới (copy ngược từ dưới lên trên để tránh ghi đè).
            for y in ((y0 + shift)..y1).rev() {
                let src = (y - shift) * stride + x0 * 4;
                let dst = y * stride + x0 * 4;
                data.copy_within(src..src + row_bytes, dst);
            }
            Some(DamageRect::new(
                x0 as u32,
                y0 as u32,
                (x1 - x0) as u32,
                shift as u32,
            ))
        }
    }

    /// Chép toàn bộ pixel RGBA sang định dạng `0x00RRGGBB` của `softbuffer`.
    pub fn copy_to_softbuffer(&self, dest: &mut [u32]) {
        let (rgba_pixels, _) = self.pixmap.data().as_chunks::<4>();
        for (dst_pixel, &[r, g, b, _]) in dest.iter_mut().zip(rgba_pixels) {
            *dst_pixel = ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
        }
    }

    /// Chỉ chép đúng các vùng [`DamageRect`] sang `softbuffer` (bỏ qua toàn bộ pixel không đổi!).
    pub fn copy_damage_to_softbuffer(&self, dest: &mut [u32], damage: &DamageReport) {
        match damage {
            DamageReport::None => {}
            DamageReport::Full => self.copy_to_softbuffer(dest),
            DamageReport::Partial(rects) => {
                let pw = self.pixmap.width() as usize;
                let ph = self.pixmap.height() as usize;
                let (rgba_pixels, _) = self.pixmap.data().as_chunks::<4>();
                for dmg in rects {
                    let x0 = (dmg.x as usize).min(pw);
                    let x1 = (dmg.right() as usize).min(pw);
                    let y0 = (dmg.y as usize).min(ph);
                    let y1 = (dmg.bottom() as usize).min(ph);
                    for y in y0..y1 {
                        let start = y * pw + x0;
                        let end = y * pw + x1;
                        if end <= dest.len() && end <= rgba_pixels.len() {
                            for (dst, &[r, g, b, _]) in
                                dest[start..end].iter_mut().zip(&rgba_pixels[start..end])
                            {
                                *dst = ((r as u32) << 16) | ((g as u32) << 8) | (b as u32);
                            }
                        }
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn render_into_pixmap(
    target: &mut PixmapMut<'_>,
    scene: &Scene,
    region: DamageRect,
    full_width: u32,
    full_height: u32,
    is_full_frame: bool,
    text_engine: &mut TextEngine,
    scale: f64,
    clip_stack: &mut Vec<RasterClip>,
) -> usize {
    let scale_f = scale as f32;
    let region_clip = region.to_f32_clip();
    let full_clip = [0.0, 0.0, full_width as f32, full_height as f32];
    let (ox, oy) = if is_full_frame {
        (0i32, 0i32)
    } else {
        (-(region.x as i32), -(region.y as i32))
    };
    let transform = Transform::from_scale(scale_f, scale_f).post_translate(ox as f32, oy as f32);

    if let Some((r, g, b)) = find_clear_color(scene) {
        target.fill(tiny_skia::Color::from_rgba8(r, g, b, 255));
    }

    let tile_w = target.width();
    let tile_h = target.height();
    clip_stack.clear();
    let root_clip = RasterClip::root(full_clip);
    clip_stack.push(root_clip);
    let mut current_mask_key = None;
    let mut active_mask: Option<Mask> = None;
    let mut executed = 0usize;

    for cmd in scene.commands() {
        match cmd {
            DrawCmd::Clear { .. } => {}
            DrawCmd::PushClip { rect } => {
                let parent = *clip_stack.last().unwrap_or(&root_clip);
                clip_stack.push(parent.push(*rect, 0.0, scale_f));
            }
            DrawCmd::PushRoundedClip { rect, radius } => {
                let parent = *clip_stack.last().unwrap_or(&root_clip);
                clip_stack.push(parent.push(*rect, *radius, scale_f));
            }
            DrawCmd::PopClip => {
                if clip_stack.len() > 1 {
                    clip_stack.pop();
                }
            }
            _ => {
                let clip = *clip_stack.last().unwrap_or(&root_clip);
                let active_clip = clip.bounds;
                let eff_clip = if is_full_frame {
                    active_clip
                } else {
                    intersect_clip(active_clip, region_clip)
                };
                if cmd_visual_bounds(cmd, scale_f, eff_clip).is_none()
                    && text_visual_bounds(cmd, scale_f, eff_clip, text_engine).is_none()
                {
                    continue;
                }

                if let DrawCmd::StrokeRoundedRect {
                    rect,
                    radius,
                    width,
                    color,
                } = cmd
                {
                    if let Some(shape) = RasterRoundedRect::stroke(*rect, *radius, *width, scale_f)
                    {
                        paint_rounded_shape_on(target, shape, *color, region, clip);
                        executed += 1;
                    }
                    continue;
                }
                if let DrawCmd::FillRoundedRect {
                    rect,
                    radius,
                    color,
                } = cmd
                    && let Some(shape) = RasterRoundedRect::filled_circle(*rect, *radius, scale_f)
                {
                    paint_rounded_shape_on(target, shape, *color, region, clip);
                    executed += 1;
                    continue;
                }

                // Text clips glyphs directly, without allocating a tile-sized mask.
                if !matches!(cmd, DrawCmd::DrawText { .. } | DrawCmd::DrawRichText { .. }) {
                    let key = (clip.bounds, clip.rounded_bounds, clip.radius);
                    if current_mask_key != Some(key) {
                        active_mask = (clip.bounds != full_clip || clip.radius > 0.0)
                            .then(|| build_clip_mask(tile_w, tile_h, clip, region))
                            .flatten();
                        current_mask_key = Some(key);
                    }
                }

                executed += 1;
                match cmd {
                    DrawCmd::BoxShadow {
                        rect,
                        radius,
                        blur,
                        offset_x,
                        offset_y,
                        color,
                    } => {
                        let steps = 3usize;
                        let blur_f = blur.max(1.0);
                        for i in 0..steps {
                            let t = (i as f32 + 1.0) / steps as f32;
                            let spread = blur_f * t * 0.7;
                            let alpha = ((color.a as f32) * (1.0 - t * 0.65) / steps as f32)
                                .clamp(0.0, 255.0) as u8;
                            let shadow_rect = Rect {
                                x: rect.x + *offset_x as f64 - spread as f64,
                                y: rect.y + *offset_y as f64 - spread as f64,
                                width: rect.width + (spread * 2.0) as f64,
                                height: rect.height + (spread * 2.0) as f64,
                            };
                            let shadow_color = Color::from_rgba8(color.r, color.g, color.b, alpha);
                            fill_rounded_rect_on(
                                target,
                                shadow_rect,
                                radius + spread * 0.5,
                                shadow_color,
                                transform,
                                active_mask.as_ref(),
                            );
                        }
                    }
                    DrawCmd::FillRoundedRect {
                        rect,
                        radius,
                        color,
                    } => {
                        fill_rounded_rect_on(
                            target,
                            *rect,
                            *radius,
                            *color,
                            transform,
                            active_mask.as_ref(),
                        );
                    }
                    DrawCmd::FillLinearGradient {
                        rect,
                        radius,
                        angle_rad,
                        start_color,
                        end_color,
                    } => {
                        fill_linear_gradient_on(
                            target,
                            *rect,
                            *radius,
                            *angle_rad,
                            *start_color,
                            *end_color,
                            transform,
                            active_mask.as_ref(),
                        );
                    }
                    DrawCmd::FillRadialGradient {
                        rect,
                        radius,
                        center,
                        start_color,
                        end_color,
                    } => {
                        fill_radial_gradient_on(
                            target,
                            *rect,
                            *radius,
                            *center,
                            *start_color,
                            *end_color,
                            transform,
                            active_mask.as_ref(),
                        );
                    }
                    DrawCmd::StrokeRoundedRect { .. } => {
                        unreachable!("borders are rasterized before path clipping")
                    }
                    DrawCmd::DrawText {
                        rect,
                        text,
                        style,
                        align,
                    } => {
                        text_engine.draw_to_pixmap_mut(
                            target,
                            *rect,
                            text,
                            *style,
                            *align,
                            scale_f,
                            TextClip::new(clip, region),
                        );
                    }
                    DrawCmd::DrawRichText {
                        rect,
                        runs,
                        align,
                        overflow,
                    } => {
                        text_engine.draw_rich_to_pixmap_mut(
                            target,
                            *rect,
                            runs,
                            *align,
                            *overflow,
                            scale_f,
                            TextClip::new(clip, region),
                        );
                    }
                    DrawCmd::DrawImage {
                        rect,
                        image,
                        radius,
                        tint,
                    } => {
                        draw_image_on(
                            target,
                            *rect,
                            image,
                            *radius,
                            *tint,
                            transform,
                            active_mask.as_ref(),
                        );
                    }
                    DrawCmd::BackdropBlur {
                        rect,
                        radius,
                        blur_radius,
                        tint,
                    } => {
                        backdrop_blur_on(
                            target,
                            *rect,
                            *radius,
                            *blur_radius,
                            *tint,
                            scale_f,
                            ox,
                            oy,
                            active_mask.as_ref(),
                        );
                    }
                    DrawCmd::FillPath {
                        path,
                        fill_rule,
                        color,
                    } => {
                        if let Some(sk_path) = crate::path::to_tiny_skia_path(path) {
                            let mut paint = Paint::default();
                            paint.set_color(color.to_tiny_skia());
                            paint.anti_alias = true;
                            let rule = match fill_rule {
                                crate::path::PathFillRule::NonZero => FillRule::Winding,
                                crate::path::PathFillRule::EvenOdd => FillRule::EvenOdd,
                            };
                            target.fill_path(
                                &sk_path,
                                &paint,
                                rule,
                                transform,
                                active_mask.as_ref(),
                            );
                        }
                    }
                    DrawCmd::StrokePath {
                        path,
                        stroke,
                        color,
                    } => {
                        if let Some(sk_path) = crate::path::to_tiny_skia_path(path) {
                            let mut paint = Paint::default();
                            paint.set_color(color.to_tiny_skia());
                            paint.anti_alias = true;
                            let sk_stroke = crate::path::to_tiny_skia_stroke(stroke);
                            target.stroke_path(
                                &sk_path,
                                &paint,
                                &sk_stroke,
                                transform,
                                active_mask.as_ref(),
                            );
                        }
                    }
                    DrawCmd::DrawSvg { rect, icon, color } => {
                        let w_px = (rect.width as f32 * scale_f).round().max(1.0) as u32;
                        let h_px = (rect.height as f32 * scale_f).round().max(1.0) as u32;
                        if let Some(img) = icon.rasterize(w_px, h_px, *color) {
                            draw_image_on(
                                target,
                                *rect,
                                &img,
                                0.0,
                                Color::from_rgb8(255, 255, 255),
                                transform,
                                active_mask.as_ref(),
                            );
                        }
                    }
                    DrawCmd::CustomShader {
                        rect,
                        radius,
                        fallback_color,
                        ..
                    } => {
                        fill_rounded_rect_on(
                            target,
                            *rect,
                            *radius,
                            *fallback_color,
                            transform,
                            active_mask.as_ref(),
                        );
                    }
                    DrawCmd::Clear { .. }
                    | DrawCmd::PushClip { .. }
                    | DrawCmd::PushRoundedClip { .. }
                    | DrawCmd::PopClip => {}
                }
            }
        }
    }

    executed
}

fn fill_rounded_rect_on(
    target: &mut PixmapMut<'_>,
    rect: Rect,
    radius: f32,
    color: Color,
    transform: Transform,
    mask: Option<&Mask>,
) {
    let Some(path) = rounded_rect_path(rect, radius) else {
        return;
    };
    let mut paint = Paint::default();
    paint.set_color(color.to_tiny_skia());
    paint.anti_alias = true;
    target.fill_path(&path, &paint, FillRule::Winding, transform, mask);
}

fn paint_rounded_shape_on(
    target: &mut PixmapMut<'_>,
    shape: RasterRoundedRect,
    color: Color,
    tile: DamageRect,
    clip: RasterClip,
) {
    let outer = RoundedPixelRect::new(shape.outer, shape.radius);
    let inner = shape
        .inner()
        .map(|rect| RoundedPixelRect::new(rect, shape.inner_radius()));
    let clip_mask = (clip.radius > 0.0)
        .then(|| RoundedPixelRect::from_bounds(clip.rounded_bounds, clip.radius));
    let clip = if clip_mask.is_some() {
        clip.bounds
    } else {
        clip.bounds.map(f32::round)
    };
    let visible = intersect_clip(shape.paint_bounds(), clip);
    let Some(bounds) = DamageRect::from_f32_bounds(visible, tile.right(), tile.bottom()) else {
        return;
    };
    let left = bounds.x.max(tile.x);
    let right = bounds.right();
    let stride = target.width() as usize * 4;
    let pixels = target.data_mut();

    // Work in window pixels. Cutting a scratch tile through an arc does not
    // change the coverage calculation at any of its pixel centers.
    for y in bounds.y.max(tile.y)..bounds.bottom() {
        let py = y as f32 + 0.5;
        let row = (y - tile.y) as usize * stride;
        let (gap_left, gap_right) = inner
            .and_then(|shape| shape.opaque_span(py))
            .unwrap_or((right, right));
        for x in (left..right.min(gap_left)).chain(left.max(gap_right)..right) {
            let px = x as f32 + 0.5;
            let mut coverage =
                outer.coverage(px, py) - inner.map_or(0.0, |shape| shape.coverage(px, py));
            if let Some(mask) = clip_mask {
                if px < clip[0] || px > clip[2] || py < clip[1] || py > clip[3] {
                    continue;
                }
                coverage *= mask.coverage(px, py);
            }
            let offset = row + (x - tile.x) as usize * 4;
            blend_covered_pixel(&mut pixels[offset..offset + 4], color, coverage);
        }
    }
}

#[derive(Clone, Copy)]
struct RoundedPixelRect {
    bounds: [f32; 4],
    center: [f32; 2],
    half: [f32; 2],
    radius: f32,
}

pub(crate) struct TextClip {
    pub(crate) bounds: [i32; 4],
    pub(crate) offset: [i32; 2],
    rounded: Option<RoundedPixelRect>,
}

impl TextClip {
    fn new(clip: RasterClip, tile: DamageRect) -> Self {
        let [x0, y0, x1, y1] = intersect_clip(snap_text_clip(clip.bounds), tile.to_f32_clip());
        let local_x = |x: f32| (x as i32 - tile.x as i32).clamp(0, tile.width as i32);
        let local_y = |y: f32| (y as i32 - tile.y as i32).clamp(0, tile.height as i32);
        Self {
            bounds: [local_x(x0), local_y(y0), local_x(x1), local_y(y1)],
            offset: [-(tile.x as i32), -(tile.y as i32)],
            rounded: (clip.radius > 0.0).then(|| {
                RoundedPixelRect::from_bounds(snap_text_clip(clip.rounded_bounds), clip.radius)
            }),
        }
    }

    #[inline]
    pub(crate) fn opacity(&self, x: i32, y: i32) -> u32 {
        self.rounded.map_or(255, |mask| {
            // Use window pixels so a damage tile cannot shift the rounded mask.
            let x = (x - self.offset[0]) as f32 + 0.5;
            let y = (y - self.offset[1]) as f32 + 0.5;
            (mask.coverage(x, y) * 255.0).round() as u32
        })
    }
}

impl RoundedPixelRect {
    fn new(rect: Rect, radius: f32) -> Self {
        Self::from_bounds(
            [
                rect.x as f32,
                rect.y as f32,
                (rect.x + rect.width) as f32,
                (rect.y + rect.height) as f32,
            ],
            radius,
        )
    }

    fn from_bounds(bounds: [f32; 4], radius: f32) -> Self {
        let [left, top, right, bottom] = bounds;
        let half = [(right - left) * 0.5, (bottom - top) * 0.5];
        Self {
            bounds,
            center: [(left + right) * 0.5, (top + bottom) * 0.5],
            half,
            radius: radius.min(half[0]).min(half[1]),
        }
    }

    fn coverage(self, x: f32, y: f32) -> f32 {
        let d = rounded_box_sdf_cpu(
            x - self.center[0],
            y - self.center[1],
            self.half[0],
            self.half[1],
            self.radius,
        );
        let t = (0.5 - d).clamp(0.0, 1.0);
        t * t * (3.0 - 2.0 * t)
    }

    /// The pixel centers fully inside a row of the hole can be skipped.
    fn opaque_span(self, y: f32) -> Option<(u32, u32)> {
        let [left, top, right, bottom] = self.bounds;
        if y < top + 0.5 || y > bottom - 0.5 {
            return None;
        }
        let inset = if y >= top + self.radius + 0.5 && y <= bottom - self.radius - 0.5 {
            0.0
        } else {
            self.radius.ceil()
        };
        let left = left + inset;
        let right = right - inset;
        (left < right).then_some((left as u32, right as u32))
    }
}

fn blend_covered_pixel(pixel: &mut [u8], color: Color, coverage: f32) {
    let alpha = (f32::from(color.a) * coverage.clamp(0.0, 1.0)).round() as u16;
    if alpha == 0 {
        return;
    }
    let inverse = 255 - alpha;
    for (dst, src) in pixel.iter_mut().zip([color.r, color.g, color.b, 255]) {
        *dst = ((u16::from(src) * alpha + u16::from(*dst) * inverse + 127) / 255) as u8;
    }
}

#[allow(clippy::too_many_arguments)]
fn fill_linear_gradient_on(
    target: &mut PixmapMut<'_>,
    rect: Rect,
    radius: f32,
    angle_rad: f32,
    start_color: Color,
    end_color: Color,
    transform: Transform,
    mask: Option<&Mask>,
) {
    let Some(path) = rounded_rect_path(rect, radius) else {
        return;
    };
    let cx = (rect.x + rect.width * 0.5) as f32;
    let cy = (rect.y + rect.height * 0.5) as f32;
    let dx = angle_rad.cos();
    let dy = angle_rad.sin();
    let half_w = (rect.width * 0.5) as f32;
    let half_h = (rect.height * 0.5) as f32;
    let start = SkiaPoint::from_xy(cx - dx * half_w, cy - dy * half_h);
    let end = SkiaPoint::from_xy(cx + dx * half_w, cy + dy * half_h);
    let stops = vec![
        GradientStop::new(0.0, start_color.to_tiny_skia()),
        GradientStop::new(1.0, end_color.to_tiny_skia()),
    ];
    let Some(shader) =
        LinearGradient::new(start, end, stops, SpreadMode::Pad, Transform::identity())
    else {
        return;
    };
    let paint = Paint {
        shader,
        anti_alias: true,
        ..Paint::default()
    };
    target.fill_path(&path, &paint, FillRule::Winding, transform, mask);
}

#[allow(clippy::too_many_arguments)]
fn fill_radial_gradient_on(
    target: &mut PixmapMut<'_>,
    rect: Rect,
    radius: f32,
    center: [f32; 2],
    start_color: Color,
    end_color: Color,
    transform: Transform,
    mask: Option<&Mask>,
) {
    let Some(path) = rounded_rect_path(rect, radius) else {
        return;
    };
    let cx = (rect.x + rect.width * center[0] as f64) as f32;
    let cy = (rect.y + rect.height * center[1] as f64) as f32;
    let grad_r = ((rect.width.max(rect.height) * 0.5) as f32).max(1.0);
    let pt = SkiaPoint::from_xy(cx, cy);
    let stops = vec![
        GradientStop::new(0.0, start_color.to_tiny_skia()),
        GradientStop::new(1.0, end_color.to_tiny_skia()),
    ];
    let Some(shader) = RadialGradient::new(
        pt,
        0.0,
        pt,
        grad_r,
        stops,
        SpreadMode::Pad,
        Transform::identity(),
    ) else {
        return;
    };
    let paint = Paint {
        shader,
        anti_alias: true,
        ..Paint::default()
    };
    target.fill_path(&path, &paint, FillRule::Winding, transform, mask);
}

#[allow(clippy::too_many_arguments)]
fn draw_image_on(
    target: &mut PixmapMut<'_>,
    rect: Rect,
    image: &ImageData,
    radius: f32,
    tint: Color,
    transform: Transform,
    mask: Option<&Mask>,
) {
    let Some(path) = rounded_rect_path(rect, radius) else {
        return;
    };
    let Some(img_size) = IntSize::from_wh(image.width(), image.height()) else {
        return;
    };

    // Chuyển straight RGBA8 * tint -> premultiplied RGBA8 cho tiny-skia.
    let src = image.rgba();
    let mut premul = vec![0u8; src.len()];
    let (src_px, _) = src.as_chunks::<4>();
    let (dst_px, _) = premul.as_chunks_mut::<4>();
    let (tr, tg, tb, ta) = (tint.r as u32, tint.g as u32, tint.b as u32, tint.a as u32);

    for (dst, &[r, g, b, a]) in dst_px.iter_mut().zip(src_px) {
        let rr = (r as u32 * tr + 127) / 255;
        let gg = (g as u32 * tg + 127) / 255;
        let bb = (b as u32 * tb + 127) / 255;
        let aa = (a as u32 * ta + 127) / 255;
        dst[0] = ((rr * aa + 127) / 255) as u8;
        dst[1] = ((gg * aa + 127) / 255) as u8;
        dst[2] = ((bb * aa + 127) / 255) as u8;
        dst[3] = aa as u8;
    }

    let Some(src_pixmap) = Pixmap::from_vec(premul, img_size) else {
        return;
    };

    let sx = rect.width as f32 / image.width() as f32;
    let sy = rect.height as f32 / image.height() as f32;
    let img_transform = Transform::from_scale(sx, sy).post_translate(rect.x as f32, rect.y as f32);

    let paint = Paint {
        shader: Pattern::new(
            src_pixmap.as_ref(),
            SpreadMode::Pad,
            FilterQuality::Bilinear,
            1.0,
            img_transform,
        ),
        anti_alias: true,
        ..Paint::default()
    };
    target.fill_path(&path, &paint, FillRule::Winding, transform, mask);
}

fn find_clear_color(scene: &Scene) -> Option<(u8, u8, u8)> {
    let mut clear = None;
    for cmd in scene.commands() {
        if let DrawCmd::Clear { r, g, b } = *cmd {
            clear = Some((r, g, b));
        }
    }
    clear
}

fn build_clip_mask(width: u32, height: u32, clip: RasterClip, tile: DamageRect) -> Option<Mask> {
    let mut mask = Mask::new(width, height)?;
    if clip.radius > 0.0 {
        let [left, top, right, bottom] = clip.bounds;
        let Some(bounds) = DamageRect::from_f32_bounds(clip.bounds, tile.right(), tile.bottom())
        else {
            return Some(mask);
        };
        let shape = RoundedPixelRect::from_bounds(clip.rounded_bounds, clip.radius);
        let pixels = mask.data_mut();
        for y in bounds.y.max(tile.y)..bounds.bottom() {
            let py = y as f32 + 0.5;
            if py < top || py > bottom {
                continue;
            }
            let row = (y - tile.y) as usize * width as usize;
            for x in bounds.x.max(tile.x)..bounds.right() {
                let px = x as f32 + 0.5;
                if px >= left && px <= right {
                    pixels[row + (x - tile.x) as usize] =
                        (shape.coverage(px, py) * 255.0).round() as u8;
                }
            }
        }
    } else {
        let [left, top, right, bottom] = clip.bounds;
        if let Some(rect) = SkiaRect::from_xywh(
            left - tile.x as f32,
            top - tile.y as f32,
            right - left,
            bottom - top,
        ) {
            mask.fill_path(
                &PathBuilder::from_rect(rect),
                FillRule::Winding,
                false,
                Transform::identity(),
            );
        }
    }
    Some(mask)
}

fn rounded_rect_path(rect: Rect, radius: f32) -> Option<Path> {
    let rect = SkiaRect::from_xywh(
        rect.x as f32,
        rect.y as f32,
        rect.width as f32,
        rect.height as f32,
    )?;
    let r = radius
        .min(rect.width() * 0.5)
        .min(rect.height() * 0.5)
        .max(0.0);
    if r == 0.0 {
        return Some(PathBuilder::from_rect(rect));
    }

    let (l, t, right, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    // Cubic approximation of a quarter circle, matching the GPU's circular corners.
    let inset = r * (1.0 - 0.552_284_8);
    let mut path = PathBuilder::new();
    path.move_to(l + r, t);
    path.line_to(right - r, t);
    path.cubic_to(right - inset, t, right, t + inset, right, t + r);
    path.line_to(right, b - r);
    path.cubic_to(right, b - inset, right - inset, b, right - r, b);
    path.line_to(l + r, b);
    path.cubic_to(l + inset, b, l, b - inset, l, b - r);
    path.line_to(l, t + r);
    path.cubic_to(l, t + inset, l + inset, t, l + r, t);
    path.close();
    path.finish()
}

fn max_backdrop_blur_pad(scene: &Scene, scale: f32) -> u32 {
    let mut max_pad = 0u32;
    for cmd in scene.commands() {
        if let DrawCmd::BackdropBlur { blur_radius, .. } = cmd {
            let p = (blur_radius.max(0.0) * scale).ceil() as u32 + 4;
            if p > max_pad {
                max_pad = p;
            }
        }
    }
    max_pad.min(64)
}

#[inline]
fn rounded_box_sdf_cpu(px: f32, py: f32, half_w: f32, half_h: f32, radius: f32) -> f32 {
    let r = radius.min(half_w).min(half_h).max(0.0);
    let qx = px.abs() - (half_w - r);
    let qy = py.abs() - (half_h - r);
    if qx > 0.0 && qy > 0.0 {
        (qx * qx + qy * qy).sqrt() - r
    } else {
        qx.max(qy) - r
    }
}

/// CPU Separable 3-pass Box Blur (xấp xỉ Gaussian chuẩn $O(W \times H)$) + bo góc SDF + phủ màu `tint`.
#[allow(clippy::too_many_arguments)]
fn backdrop_blur_on(
    target: &mut PixmapMut<'_>,
    rect: Rect,
    radius: f32,
    blur_radius: f32,
    tint: Color,
    scale: f32,
    ox: i32,
    oy: i32,
    mask: Option<&Mask>,
) {
    if rect.width <= 0.0 || rect.height <= 0.0 {
        return;
    }
    let tw = target.width() as i32;
    let th = target.height() as i32;
    if tw <= 0 || th <= 0 {
        return;
    }

    let rx0_f = rect.x as f32 * scale + ox as f32;
    let ry0_f = rect.y as f32 * scale + oy as f32;
    let rw_f = rect.width as f32 * scale;
    let rh_f = rect.height as f32 * scale;
    let rad_px = radius.max(0.0) * scale;
    let br = ((blur_radius.max(0.0) * scale * 0.5).round() as i32).clamp(1, 24);

    let dx0 = (rx0_f.floor() as i32).clamp(0, tw);
    let dy0 = (ry0_f.floor() as i32).clamp(0, th);
    let dx1 = ((rx0_f + rw_f).ceil() as i32).clamp(0, tw);
    let dy1 = ((ry0_f + rh_f).ceil() as i32).clamp(0, th);
    if dx1 <= dx0 || dy1 <= dy0 {
        return;
    }

    // Lấy mẫu vùng mở rộng `pad = br * 3` để 3 lượt box blur không bị biên cứng.
    let pad = br * 3;
    let sx0 = (dx0 - pad).max(0);
    let sy0 = (dy0 - pad).max(0);
    let sx1 = (dx1 + pad).min(tw);
    let sy1 = (dy1 + pad).min(th);
    let sw = (sx1 - sx0) as usize;
    let sh = (sy1 - sy0) as usize;
    if sw == 0 || sh == 0 {
        return;
    }

    let stride = tw as usize * 4;
    let pixels = target.data_mut();
    let mut buf_a = vec![0u8; sw * sh * 4];
    let mut buf_b = vec![0u8; sw * sh * 4];
    for y in 0..sh {
        let src_row = (sy0 as usize + y) * stride + (sx0 as usize) * 4;
        let dst_row = y * sw * 4;
        buf_a[dst_row..dst_row + sw * 4].copy_from_slice(&pixels[src_row..src_row + sw * 4]);
    }

    let r = br as isize;
    let win = (2 * br + 1) as u32;
    for _ in 0..3 {
        // Horizontal pass: buf_a -> buf_b
        for y in 0..sh {
            let row = y * sw * 4;
            for x in 0..sw {
                let mut sr = 0u32;
                let mut sg = 0u32;
                let mut sb = 0u32;
                for k in -r..=r {
                    let cx = (x as isize + k).clamp(0, (sw - 1) as isize) as usize;
                    let idx = row + cx * 4;
                    sr += buf_a[idx] as u32;
                    sg += buf_a[idx + 1] as u32;
                    sb += buf_a[idx + 2] as u32;
                }
                let out = row + x * 4;
                buf_b[out] = (sr / win) as u8;
                buf_b[out + 1] = (sg / win) as u8;
                buf_b[out + 2] = (sb / win) as u8;
                buf_b[out + 3] = 255;
            }
        }
        // Vertical pass: buf_b -> buf_a
        for x in 0..sw {
            for y in 0..sh {
                let mut sr = 0u32;
                let mut sg = 0u32;
                let mut sb = 0u32;
                for k in -r..=r {
                    let cy = (y as isize + k).clamp(0, (sh - 1) as isize) as usize;
                    let idx = (cy * sw + x) * 4;
                    sr += buf_b[idx] as u32;
                    sg += buf_b[idx + 1] as u32;
                    sb += buf_b[idx + 2] as u32;
                }
                let out = (y * sw + x) * 4;
                buf_a[out] = (sr / win) as u8;
                buf_a[out + 1] = (sg / win) as u8;
                buf_a[out + 2] = (sb / win) as u8;
                buf_a[out + 3] = 255;
            }
        }
    }

    let half_w = rw_f * 0.5;
    let half_h = rh_f * 0.5;
    let cx_f = rx0_f + half_w;
    let cy_f = ry0_f + half_h;
    let ta = tint.a as f32 / 255.0;
    let mask_data = mask.map(Mask::data);
    let dst = target.data_mut();

    for py in dy0..dy1 {
        let local_y = (py - sy0) as usize;
        for px in dx0..dx1 {
            let d = rounded_box_sdf_cpu(
                px as f32 + 0.5 - cx_f,
                py as f32 + 0.5 - cy_f,
                half_w,
                half_h,
                rad_px,
            );
            let mut cov = (0.5 - d).clamp(0.0, 1.0);
            if cov <= 0.001 {
                continue;
            }
            if let Some(md) = mask_data {
                let m = md[(py as usize) * (tw as usize) + (px as usize)] as f32 / 255.0;
                cov *= m;
                if cov <= 0.001 {
                    continue;
                }
            }

            let bidx = (local_y * sw + (px - sx0) as usize) * 4;
            let br_c = buf_a[bidx] as f32;
            let bg_c = buf_a[bidx + 1] as f32;
            let bb_c = buf_a[bidx + 2] as f32;

            let tr_c = br_c * (1.0 - ta) + tint.r as f32 * ta;
            let tg_c = bg_c * (1.0 - ta) + tint.g as f32 * ta;
            let tb_c = bb_c * (1.0 - ta) + tint.b as f32 * ta;

            let pidx = (py as usize) * stride + (px as usize) * 4;
            dst[pidx] = (tr_c * cov + dst[pidx] as f32 * (1.0 - cov)).round() as u8;
            dst[pidx + 1] = (tg_c * cov + dst[pidx + 1] as f32 * (1.0 - cov)).round() as u8;
            dst[pidx + 2] = (tb_c * cov + dst[pidx + 2] as f32 * (1.0 - cov)).round() as u8;
            dst[pidx + 3] = 255;
        }
    }
}
