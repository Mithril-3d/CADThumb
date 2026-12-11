use std::io::Read;

use flate2::read::ZlibDecoder;

use crate::gcode;
use crate::image_decode::decode_image_bytes;
use crate::mesh::{RgbaImage, ThumbnailContent};

const MAX_DECOMPRESSED_GCODE: usize = 32 * 1024 * 1024;
const MAX_THUMB_PAYLOAD: usize = 16 * 1024 * 1024;

/// Parses PrusaSlicer / OrcaSlicer Binary G-code (.bgcode, magic `GCDE`).
/// Prefers the largest embedded Thumbnail block (PNG, JPEG, or QOI);
/// falls back to decompressing G-code blocks and rendering the 3D toolpath.
pub fn parse_bgcode(data: &[u8]) -> Result<ThumbnailContent, String> {
    if data.len() < 10 || &data[0..4] != b"GCDE" {
        return Err("Not a valid Binary G-code (GCDE) file.".to_string());
    }
    let _version = u32::from_le_bytes([data[4], data[5], data[6], data[7]]);
    let checksum_type = u16::from_le_bytes([data[8], data[9]]);
    let crc_len: usize = if checksum_type == 1 { 4 } else { 0 };

    let mut pos = 10usize;
    let mut best_img: Option<RgbaImage> = None;
    let mut best_area = 0u64;
    let mut gcode_text = Vec::new();

    while pos + 8 <= data.len() {
        let block_type = u16::from_le_bytes([data[pos], data[pos + 1]]);
        let compression = u16::from_le_bytes([data[pos + 2], data[pos + 3]]);
        let uncompressed_size =
            u32::from_le_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]])
                as usize;
        pos += 8;

        let payload_size = if compression != 0 {
            if pos + 4 > data.len() {
                break;
            }
            let cs =
                u32::from_le_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]])
                    as usize;
            pos += 4;
            cs
        } else {
            uncompressed_size
        };

        // Block-specific parameter header length per libbgcode specification
        let params_len: usize = match block_type {
            0 => 2, // FileMetadata: encoding (u16)
            1 => 2, // GCode: encoding (u16)
            2 => 2, // SlicerMetadata: encoding (u16)
            3 => 2, // PrinterMetadata: encoding (u16)
            4 => 2, // PrintMetadata: encoding (u16)
            5 => 6, // Thumbnail: format (u16), width (u16), height (u16)
            _ => break,
        };

        if pos + params_len > data.len() {
            break;
        }
        let params = &data[pos..pos + params_len];
        pos += params_len;

        if pos.saturating_add(payload_size) > data.len() {
            break;
        }
        let payload = &data[pos..pos + payload_size];
        pos += payload_size;
        pos = pos.saturating_add(crc_len);

        if block_type == 5 && compression == 0 && payload.len() <= MAX_THUMB_PAYLOAD {
            let fmt = u16::from_le_bytes([params[0], params[1]]);
            let img = match fmt {
                0 | 1 => decode_image_bytes(payload), // 0 = PNG, 1 = JPG
                2 => decode_qoi(payload),             // 2 = QOI
                _ => None,
            };
            if let Some(img) = img {
                let area = (img.width as u64) * (img.height as u64);
                if area > best_area {
                    best_area = area;
                    best_img = Some(img);
                }
            }
        } else if block_type == 1 && best_img.is_none() && gcode_text.len() < MAX_DECOMPRESSED_GCODE
        {
            let encoding = u16::from_le_bytes([params[0], params[1]]);
            if encoding == 0 {
                // Plain ASCII G-code (uncompressed or deflate/zlib)
                let remaining = MAX_DECOMPRESSED_GCODE - gcode_text.len();
                if compression == 0 {
                    let take = payload.len().min(remaining);
                    gcode_text.extend_from_slice(&payload[..take]);
                    gcode_text.push(b'\n');
                } else if compression == 1 {
                    let mut dec = ZlibDecoder::new(payload).take(remaining as u64);
                    let _ = dec.read_to_end(&mut gcode_text);
                    gcode_text.push(b'\n');
                }
            }
        }
    }

    if let Some(img) = best_img {
        return Ok(ThumbnailContent::EmbeddedImage(img));
    }
    if !gcode_text.is_empty() {
        return gcode::parse_gcode(&gcode_text);
    }
    Err("No thumbnail or readable G-code found in .bgcode file.".to_string())
}

/// Minimal, panic-free QOI (Quite OK Image) decoder for PrusaSlicer bgcode thumbnails.
fn decode_qoi(data: &[u8]) -> Option<RgbaImage> {
    if data.len() < 22 || &data[0..4] != b"qoif" {
        return None;
    }
    let w = u32::from_be_bytes([data[4], data[5], data[6], data[7]]);
    let h = u32::from_be_bytes([data[8], data[9], data[10], data[11]]);
    if w < 8 || h < 8 || (w as u64) * (h as u64) > 16_000_000 {
        return None;
    }

    let pixel_count = (w as usize) * (h as usize);
    let mut pixels = vec![0u8; pixel_count * 4];
    let mut index = [[0u8; 4]; 64];
    let mut px = [0u8, 0u8, 0u8, 255u8];
    let mut p = 14usize;
    let end = data.len().saturating_sub(8);
    let mut run = 0usize;

    for i in 0..pixel_count {
        if run > 0 {
            run -= 1;
        } else if p < end {
            let b1 = data[p];
            p += 1;
            if b1 == 0xFE {
                if p + 3 > data.len() {
                    break;
                }
                px[0] = data[p];
                px[1] = data[p + 1];
                px[2] = data[p + 2];
                p += 3;
            } else if b1 == 0xFF {
                if p + 4 > data.len() {
                    break;
                }
                px = [data[p], data[p + 1], data[p + 2], data[p + 3]];
                p += 4;
            } else {
                match b1 & 0xC0 {
                    0x00 => {
                        px = index[(b1 & 0x3F) as usize];
                    }
                    0x40 => {
                        px[0] = px[0].wrapping_add(((b1 >> 4) & 0x03).wrapping_sub(2));
                        px[1] = px[1].wrapping_add(((b1 >> 2) & 0x03).wrapping_sub(2));
                        px[2] = px[2].wrapping_add((b1 & 0x03).wrapping_sub(2));
                    }
                    0x80 => {
                        if p >= data.len() {
                            break;
                        }
                        let b2 = data[p];
                        p += 1;
                        let vg = (b1 & 0x3F).wrapping_sub(32);
                        px[0] = px[0].wrapping_add(vg.wrapping_sub(8).wrapping_add((b2 >> 4) & 0x0F));
                        px[1] = px[1].wrapping_add(vg);
                        px[2] = px[2].wrapping_add(vg.wrapping_sub(8).wrapping_add(b2 & 0x0F));
                    }
                    _ => {
                        run = (b1 & 0x3F) as usize;
                    }
                }
            }
            let hash = (px[0] as usize * 3
                + px[1] as usize * 5
                + px[2] as usize * 7
                + px[3] as usize * 11)
                & 63;
            index[hash] = px;
        }
        let o = i * 4;
        pixels[o..o + 4].copy_from_slice(&px);
    }

    Some(RgbaImage {
        width: w,
        height: h,
        pixels,
    })
}
