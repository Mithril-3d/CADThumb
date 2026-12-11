use std::io::Cursor;

use crate::mesh::RgbaImage;

const MAX_PIXELS: u64 = 16_000_000;

pub fn decode_image_bytes(data: &[u8]) -> Option<RgbaImage> {
    if data.len() < 16 {
        return None;
    }
    if data.starts_with(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]) {
        return decode_png(data);
    }
    if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return decode_jpeg(data);
    }
    if data.starts_with(b"BM") {
        return decode_bmp(data);
    }
    None
}

pub fn decode_png(data: &[u8]) -> Option<RgbaImage> {
    let mut decoder = png::Decoder::new(Cursor::new(data));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let info = reader.info();
    let w = info.width;
    let h = info.height;
    if w < 8 || h < 8 || (w as u64) * (h as u64) > MAX_PIXELS {
        return None;
    }
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let frame = reader.next_frame(&mut buf).ok()?;
    let bytes = &buf[..frame.buffer_size()];
    let mut rgba = Vec::with_capacity((w as usize) * (h as usize) * 4);
    match frame.color_type {
        png::ColorType::Rgba => rgba.extend_from_slice(bytes),
        png::ColorType::Rgb => {
            for px in bytes.chunks_exact(3) {
                rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
        }
        png::ColorType::GrayscaleAlpha => {
            for px in bytes.chunks_exact(2) {
                rgba.extend_from_slice(&[px[0], px[0], px[0], px[1]]);
            }
        }
        png::ColorType::Grayscale => {
            for &g in bytes {
                rgba.extend_from_slice(&[g, g, g, 255]);
            }
        }
        _ => return None,
    }
    if rgba.len() != (w as usize) * (h as usize) * 4 {
        return None;
    }
    Some(RgbaImage {
        width: w,
        height: h,
        pixels: rgba,
    })
}

pub fn decode_jpeg(data: &[u8]) -> Option<RgbaImage> {
    let mut decoder = jpeg_decoder::Decoder::new(Cursor::new(data));
    decoder.read_info().ok()?;
    let info = decoder.info()?;
    let w = info.width as u32;
    let h = info.height as u32;
    if w < 8 || h < 8 || (w as u64) * (h as u64) > MAX_PIXELS {
        return None;
    }
    let pixels = decoder.decode().ok()?;
    let mut rgba = Vec::with_capacity((w as usize) * (h as usize) * 4);
    match info.pixel_format {
        jpeg_decoder::PixelFormat::RGB24 => {
            for px in pixels.chunks_exact(3) {
                rgba.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
        }
        jpeg_decoder::PixelFormat::L8 => {
            for &g in &pixels {
                rgba.extend_from_slice(&[g, g, g, 255]);
            }
        }
        jpeg_decoder::PixelFormat::CMYK32 => {
            for px in pixels.chunks_exact(4) {
                let c = px[0] as u32;
                let m = px[1] as u32;
                let y = px[2] as u32;
                let k = px[3] as u32;
                let r = ((255 - c) * (255 - k) / 255) as u8;
                let g = ((255 - m) * (255 - k) / 255) as u8;
                let b = ((255 - y) * (255 - k) / 255) as u8;
                rgba.extend_from_slice(&[r, g, b, 255]);
            }
        }
        _ => return None,
    }
    if rgba.len() != (w as usize) * (h as usize) * 4 {
        return None;
    }
    Some(RgbaImage {
        width: w,
        height: h,
        pixels: rgba,
    })
}

/// Decodes uncompressed 24bpp or 32bpp Windows BMP (commonly embedded in SOLIDWORKS).
pub fn decode_bmp(data: &[u8]) -> Option<RgbaImage> {
    if data.len() < 54 || &data[0..2] != b"BM" {
        return None;
    }
    let pixel_offset = u32::from_le_bytes(data[10..14].try_into().ok()?) as usize;
    let dib_size = u32::from_le_bytes(data[14..18].try_into().ok()?) as usize;
    if dib_size < 40 || pixel_offset >= data.len() {
        return None;
    }
    let width = i32::from_le_bytes(data[18..22].try_into().ok()?);
    let height_raw = i32::from_le_bytes(data[22..26].try_into().ok()?);
    let planes = u16::from_le_bytes(data[26..28].try_into().ok()?);
    let bpp = u16::from_le_bytes(data[28..30].try_into().ok()?);
    let compression = u32::from_le_bytes(data[30..34].try_into().ok()?);

    if planes != 1 || (bpp != 24 && bpp != 32) || (compression != 0 && compression != 3) {
        return None;
    }
    if width < 8 || height_raw == 0 || height_raw == i32::MIN {
        return None;
    }
    let top_down = height_raw < 0;
    let w = width as u32;
    let h = height_raw.unsigned_abs();
    if h < 8 || (w as u64) * (h as u64) > MAX_PIXELS {
        return None;
    }

    let bytes_per_pixel = (bpp / 8) as usize;
    let row_stride = ((w as usize) * bytes_per_pixel + 3) & !3;
    let needed = pixel_offset.checked_add(row_stride.checked_mul(h as usize)?)?;
    if needed > data.len() {
        return None;
    }

    let mut rgba = vec![0u8; (w as usize) * (h as usize) * 4];
    for y in 0..(h as usize) {
        let src_y = if top_down { y } else { (h as usize) - 1 - y };
        let src_row = pixel_offset + src_y * row_stride;
        let dst_row = y * (w as usize) * 4;
        for x in 0..(w as usize) {
            let s = src_row + x * bytes_per_pixel;
            let d = dst_row + x * 4;
            rgba[d] = data[s + 2];
            rgba[d + 1] = data[s + 1];
            rgba[d + 2] = data[s];
            rgba[d + 3] = 255;
        }
    }
    Some(RgbaImage {
        width: w,
        height: h,
        pixels: rgba,
    })
}
