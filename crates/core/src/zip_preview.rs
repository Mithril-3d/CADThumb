use std::io::{Cursor, Read};

use zip::ZipArchive;

use crate::image_decode::decode_image_bytes;
use crate::mesh::RgbaImage;

const MAX_THUMB_BYTES: u64 = 16 * 1024 * 1024;

/// Extracts the highest-resolution embedded preview image from ZIP-based CAD archives:
/// - SolidCraft (.sc): `cache/thumbnail.png`
/// - FreeCAD (.fcstd): `thumbnails/Thumbnail.png`
/// - Fusion 360 (.f3d): `FusionAssetName/.../*.png` or `*.jpg`
pub fn extract_zip_preview(data: &[u8]) -> Result<RgbaImage, String> {
    let mut archive =
        ZipArchive::new(Cursor::new(data)).map_err(|_| "Invalid ZIP CAD archive.".to_string())?;

    let mut candidates: Vec<(usize, String)> = Vec::new();
    for i in 0..archive.len() {
        let Ok(entry) = archive.by_index(i) else {
            continue;
        };
        let name = entry.name().to_string();
        let low = name.to_ascii_lowercase();
        let is_img = low.ends_with(".png")
            || low.ends_with(".jpg")
            || low.ends_with(".jpeg")
            || low.ends_with(".bmp");
        if !is_img {
            continue;
        }
        let prio = if low == "cache/thumbnail.png" {
            0 // SolidCraft (.sc)
        } else if low == "thumbnails/thumbnail.png" {
            1 // FreeCAD (.fcstd)
        } else if low.contains("thumbnail") || low.contains("preview") {
            2
        } else {
            3
        };
        candidates.push((prio, name));
    }
    candidates.sort_by_key(|(prio, name)| (*prio, name.len()));

    let mut best: Option<RgbaImage> = None;
    let mut best_area = 0u64;
    for (_, name) in candidates.into_iter().take(12) {
        let Ok(entry) = archive.by_name(&name) else {
            continue;
        };
        let mut buf = Vec::new();
        if entry.take(MAX_THUMB_BYTES + 1).read_to_end(&mut buf).is_err() {
            continue;
        }
        if (buf.len() as u64) > MAX_THUMB_BYTES {
            continue;
        }
        if let Some(img) = decode_image_bytes(&buf) {
            let area = (img.width as u64) * (img.height as u64);
            if area > best_area {
                best_area = area;
                best = Some(img);
            }
        }
    }

    best.ok_or_else(|| "No embedded preview image found in CAD archive.".to_string())
}
