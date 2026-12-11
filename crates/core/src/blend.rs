use std::io::Read;

use flate2::read::GzDecoder;

use crate::mesh::RgbaImage;

const MAX_SCAN_BYTES: usize = 2 * 1024 * 1024;

/// Extracts the embedded RGBA thumbnail from Blender (.blend) files.
/// Supports both uncompressed and gzip-compressed .blend files.
pub fn extract_blend_thumbnail(data: &[u8]) -> Result<RgbaImage, String> {
    let owned: Vec<u8>;
    let bytes: &[u8] = if data.len() >= 2 && data[0] == 0x1F && data[1] == 0x8B {
        // Gzip-compressed .blend: decompress only the header region where TEST block lives
        let mut buf = Vec::new();
        let mut gz = GzDecoder::new(data).take(MAX_SCAN_BYTES as u64);
        let _ = gz.read_to_end(&mut buf);
        owned = buf;
        &owned
    } else {
        data
    };

    if bytes.len() < 32 || &bytes[0..7] != b"BLENDER" {
        return Err("Not a valid Blender (.blend) file.".to_string());
    }

    let ptr_size: usize = match bytes[7] {
        b'-' => 8, // 64-bit
        b'_' => 4, // 32-bit
        _ => return Err("Unknown .blend pointer size.".to_string()),
    };
    let big_endian = match bytes[8] {
        b'v' => false,
        b'V' => true,
        _ => return Err("Unknown .blend endianness.".to_string()),
    };
    let block_header_size = 4 + 4 + ptr_size + 4 + 4; // code + size + old_ptr + sdna_nr + count

    let mut pos = 12usize;
    let limit = bytes.len().min(MAX_SCAN_BYTES);
    let mut blocks_checked = 0usize;

    while pos + block_header_size <= limit && blocks_checked < 64 {
        blocks_checked += 1;
        let code = &bytes[pos..pos + 4];
        let size = read_u32(&bytes[pos + 4..pos + 8], big_endian) as usize;
        pos += block_header_size;

        if code == b"ENDB" {
            break;
        }
        if pos.saturating_add(size) > bytes.len() {
            break;
        }

        if code == b"TEST" && size >= 8 {
            let payload = &bytes[pos..pos + size];
            let w = read_u32(&payload[0..4], big_endian);
            let h = read_u32(&payload[4..8], big_endian);
            if (8..=2048).contains(&w) && (8..=2048).contains(&h) {
                let expected = 8 + (w as usize) * (h as usize) * 4;
                if payload.len() >= expected {
                    // Blender TEST thumbnails are stored bottom-up RGBA8888
                    let mut pixels = vec![0u8; (w as usize) * (h as usize) * 4];
                    let row_bytes = (w as usize) * 4;
                    for y in 0..(h as usize) {
                        let src_row = 8 + ((h as usize) - 1 - y) * row_bytes;
                        let dst_row = y * row_bytes;
                        pixels[dst_row..dst_row + row_bytes]
                            .copy_from_slice(&payload[src_row..src_row + row_bytes]);
                    }
                    return Ok(RgbaImage {
                        width: w,
                        height: h,
                        pixels,
                    });
                }
            }
        }
        pos += size;
    }

    Err("No embedded thumbnail found in .blend file.".to_string())
}

#[inline]
fn read_u32(b: &[u8], be: bool) -> u32 {
    let arr = [b[0], b[1], b[2], b[3]];
    if be {
        u32::from_be_bytes(arr)
    } else {
        u32::from_le_bytes(arr)
    }
}
