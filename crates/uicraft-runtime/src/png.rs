//! Bộ mã hóa ảnh PNG thuần Rust (**0 dependency**) dành cho chụp ảnh màn hình / visual verification
//! (`SoftwareRenderer::encode_png`, `GpuOffscreenRenderer::encode_png`, và MCP tool `take_screenshot`).
//!
//! Xuất chuẩn PNG RGBA 8-bit hợp lệ 100% theo ISO/IEC 15948 (chữ ký PNG + `IHDR` + `IDAT`
//! bọc trong luồng zlib RFC 1950 với khối DEFLATE stored RFC 1951 + Adler-32 + CRC32 + `IEND`).

const PNG_SIGNATURE: [u8; 8] = [137, 80, 78, 71, 13, 10, 26, 10];
const MAX_STORED_BLOCK: usize = 65_535;

/// Mã hóa bộ đệm **straight RGBA8** (`width * height * 4` byte) thành ảnh PNG hợp lệ.
pub fn encode_png_rgba(width: u32, height: u32, rgba: &[u8]) -> Option<Vec<u8>> {
    if width == 0 || height == 0 {
        return None;
    }
    let row_bytes = (width as usize).checked_mul(4)?;
    let expected = row_bytes.checked_mul(height as usize)?;
    if rgba.len() != expected {
        return None;
    }

    // Dựng dữ liệu scanline thô: mỗi hàng gồm 1 byte filter = 0 (None) + row_bytes RGBA.
    let raw_len = (row_bytes + 1).checked_mul(height as usize)?;
    let mut raw = Vec::with_capacity(raw_len);
    for y in 0..height as usize {
        raw.push(0);
        let start = y * row_bytes;
        raw.extend_from_slice(&rgba[start..start + row_bytes]);
    }

    let zlib = wrap_zlib_stored(&raw);

    let mut out = Vec::with_capacity(8 + 25 + zlib.len() + 24);
    out.extend_from_slice(&PNG_SIGNATURE);

    // IHDR: width(4), height(4), bit_depth=8, color_type=6 (RGBA), compression=0, filter=0, interlace=0
    let mut ihdr = [0u8; 13];
    ihdr[0..4].copy_from_slice(&width.to_be_bytes());
    ihdr[4..8].copy_from_slice(&height.to_be_bytes());
    ihdr[8] = 8;
    ihdr[9] = 6;
    ihdr[10] = 0;
    ihdr[11] = 0;
    ihdr[12] = 0;
    write_chunk(&mut out, b"IHDR", &ihdr);
    write_chunk(&mut out, b"IDAT", &zlib);
    write_chunk(&mut out, b"IEND", &[]);
    Some(out)
}

/// Chuyển đổi bộ đệm **premultiplied RGBA8** (đầu ra của `tiny-skia::Pixmap`) sang straight RGBA8
/// rồi mã hóa thành ảnh PNG hợp lệ.
pub fn encode_png_premultiplied_rgba(
    width: u32,
    height: u32,
    premul_rgba: &[u8],
) -> Option<Vec<u8>> {
    let expected = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)?;
    if premul_rgba.len() != expected {
        return None;
    }
    let mut straight = Vec::with_capacity(expected);
    for &[r, g, b, a] in premul_rgba.as_chunks::<4>().0 {
        if a == 0 {
            straight.extend_from_slice(&[0, 0, 0, 0]);
        } else if a == 255 {
            straight.extend_from_slice(&[r, g, b, 255]);
        } else {
            let af = a as f32;
            let ur = ((r as f32 * 255.0) / af).round().clamp(0.0, 255.0) as u8;
            let ug = ((g as f32 * 255.0) / af).round().clamp(0.0, 255.0) as u8;
            let ub = ((b as f32 * 255.0) / af).round().clamp(0.0, 255.0) as u8;
            straight.extend_from_slice(&[ur, ug, ub, a]);
        }
    }
    encode_png_rgba(width, height, &straight)
}

fn write_chunk(out: &mut Vec<u8>, chunk_type: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(chunk_type);
    out.extend_from_slice(data);
    let crc = crc32_chunk(chunk_type, data);
    out.extend_from_slice(&crc.to_be_bytes());
}

fn wrap_zlib_stored(raw: &[u8]) -> Vec<u8> {
    let block_count = raw.len().div_ceil(MAX_STORED_BLOCK).max(1);
    let mut zlib = Vec::with_capacity(2 + raw.len() + block_count * 5 + 4);
    // Zlib header: CMF=0x78 (DEFLATE, 32K window), FLG=0x01 (no dict, fastest, checksum valid: 0x7801 % 31 == 0)
    zlib.push(0x78);
    zlib.push(0x01);

    if raw.is_empty() {
        zlib.push(0x01); // BFINAL=1, BTYPE=00 (stored)
        zlib.extend_from_slice(&0u16.to_le_bytes());
        zlib.extend_from_slice(&(!0u16).to_le_bytes());
    } else {
        let mut offset = 0usize;
        while offset < raw.len() {
            let end = (offset + MAX_STORED_BLOCK).min(raw.len());
            let is_final = end == raw.len();
            let len = (end - offset) as u16;
            zlib.push(u8::from(is_final));
            zlib.extend_from_slice(&len.to_le_bytes());
            zlib.extend_from_slice(&(!len).to_le_bytes());
            zlib.extend_from_slice(&raw[offset..end]);
            offset = end;
        }
    }

    let adler = adler32(raw);
    zlib.extend_from_slice(&adler.to_be_bytes());
    zlib
}

fn adler32(data: &[u8]) -> u32 {
    const MOD_ADLER: u32 = 65_521;
    let mut s1: u32 = 1;
    let mut s2: u32 = 0;
    for &b in data {
        s1 = (s1 + b as u32) % MOD_ADLER;
        s2 = (s2 + s1) % MOD_ADLER;
    }
    (s2 << 16) | s1
}

fn crc32_chunk(chunk_type: &[u8; 4], data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in chunk_type.iter().chain(data.iter()) {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_valid_png_signature_ihdr_idat_and_iend() {
        let rgba = [
            255, 0, 0, 255, 0, 255, 0, 255, // row 0
            0, 0, 255, 255, 255, 255, 255, 128, // row 1
        ];
        let png = encode_png_rgba(2, 2, &rgba).expect("valid png");
        assert_eq!(&png[0..8], &PNG_SIGNATURE);
        assert_eq!(&png[12..16], b"IHDR");
        assert_eq!(u32::from_be_bytes(png[16..20].try_into().unwrap()), 2);
        assert_eq!(u32::from_be_bytes(png[20..24].try_into().unwrap()), 2);
        assert_eq!(&png[png.len() - 8..png.len() - 4], b"IEND");
    }
}
