use std::io::{Cursor, Read};

use crate::image_decode::decode_image_bytes;
use crate::mesh::RgbaImage;

const MAX_STREAMS: usize = 256;
const MAX_STREAM_BYTES: u64 = 16 * 1024 * 1024;

/// Safely extracts an embedded preview image (PNG/JPEG/BMP) from an OLE2 Compound File
/// such as SOLIDWORKS (.sldprt/.sldasm/.slddrw) or eDrawings (.eprt/.easm/.edrw),
/// without ever launching SOLIDWORKS or acquiring an exclusive file lock.
pub fn extract_compound_preview(data: &[u8]) -> Option<RgbaImage> {
    if let Ok(mut comp) = cfb::CompoundFile::open(Cursor::new(data)) {
        let mut paths: Vec<String> = Vec::new();
        for entry in comp.walk() {
            if entry.is_stream() {
                paths.push(entry.path().to_string_lossy().into_owned());
                if paths.len() >= MAX_STREAMS {
                    break;
                }
            }
        }
        // Prioritize streams named PreviewPNG / Preview
        paths.sort_by_key(|p| {
            let low = p.to_ascii_lowercase();
            let prio = if low.contains("previewpng") {
                0
            } else if low.contains("preview") {
                1
            } else {
                2
            };
            (prio, p.len())
        });

        let mut best: Option<RgbaImage> = None;
        let mut best_area = 0u64;
        for path in paths {
            let Ok(stream) = comp.open_stream(&path) else {
                continue;
            };
            if stream.len() == 0 || stream.len() > MAX_STREAM_BYTES {
                continue;
            }
            let mut buf = Vec::with_capacity(stream.len() as usize);
            if stream.take(MAX_STREAM_BYTES + 1).read_to_end(&mut buf).is_err() {
                continue;
            }
            if let Some(img) = find_and_decode_embedded_image(&buf) {
                let area = (img.width as u64) * (img.height as u64);
                if area > best_area {
                    best_area = area;
                    best = Some(img);
                }
            }
        }
        if best.is_some() {
            return best;
        }
    }

    // Fallback: direct scan for PNG/JPEG signature (not naive 2-byte "BM" scan)
    find_and_decode_embedded_image(data)
}

fn find_and_decode_embedded_image(bytes: &[u8]) -> Option<RgbaImage> {
    if bytes.len() < 16 {
        return None;
    }
    // Check offset 0 directly first
    if let Some(img) = decode_image_bytes(bytes) {
        return Some(img);
    }
    // Search for strong PNG or JPEG headers (and validated BMP headers)
    for i in 0..bytes.len().saturating_sub(16) {
        if bytes[i] == 0x89
            && bytes[i + 1] == 0x50
            && bytes[i + 2] == 0x4E
            && bytes[i + 3] == 0x47
            && bytes[i + 4] == 0x0D
            && bytes[i + 5] == 0x0A
            && bytes[i + 6] == 0x1A
            && bytes[i + 7] == 0x0A
        {
            if let Some(img) = decode_image_bytes(&bytes[i..]) {
                return Some(img);
            }
        } else if bytes[i] == 0xFF
            && bytes[i + 1] == 0xD8
            && bytes[i + 2] == 0xFF
            && matches!(bytes[i + 3], 0xE0 | 0xE1 | 0xDB | 0xFE)
        {
            if let Some(img) = decode_image_bytes(&bytes[i..]) {
                return Some(img);
            }
        } else if bytes[i] == b'B'
            && bytes[i + 1] == b'M'
            && i + 54 <= bytes.len()
            && u32::from_le_bytes([bytes[i + 14], bytes[i + 15], bytes[i + 16], bytes[i + 17]]) == 40
        {
            if let Some(img) = decode_image_bytes(&bytes[i..]) {
                return Some(img);
            }
        }
    }
    None
}
