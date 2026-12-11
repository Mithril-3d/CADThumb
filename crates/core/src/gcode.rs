use base64::Engine as _;

use crate::image_decode::decode_image_bytes;
use crate::mesh::{MeshData, RgbaImage, ThumbnailContent, Triangle, UpAxis, Vec3, MAX_TRIANGLES};

pub fn parse_gcode(data: &[u8]) -> Result<ThumbnailContent, String> {
    let text = String::from_utf8_lossy(data);

    // 1. Check for slicer-embedded thumbnail (PrusaSlicer, OrcaSlicer, Bambu Studio, Cura, SuperSlicer)
    if let Some(img) = try_extract_gcode_thumbnail(&text) {
        return Ok(ThumbnailContent::EmbeddedImage(img));
    }

    // 2. Otherwise build 3D extruded toolpath mesh (supporting G0, G1, G2, G3)
    let mut triangles = Vec::new();
    let mut pos = Vec3::ZERO;
    let mut e = 0.0f32;
    let mut abs_xyz = true;
    let mut abs_e = true;
    let width = 0.42f32;
    let height = 0.20f32;

    for raw in text.lines() {
        let code = raw.split(';').next().unwrap_or("").trim();
        if code.is_empty() {
            continue;
        }
        let mut parts = code.split_ascii_whitespace();
        let Some(cmd_raw) = parts.next() else {
            continue;
        };
        let cmd = cmd_raw.to_ascii_uppercase();
        match cmd.as_str() {
            "G90" => {
                abs_xyz = true;
                continue;
            }
            "G91" => {
                abs_xyz = false;
                continue;
            }
            "M82" => {
                abs_e = true;
                continue;
            }
            "M83" => {
                abs_e = false;
                continue;
            }
            "G92" => {
                for w in parts {
                    let b = w.as_bytes();
                    if b.len() < 2 {
                        continue;
                    }
                    if let Ok(v) = w[1..].parse::<f32>() {
                        if !v.is_finite() {
                            continue;
                        }
                        match b[0].to_ascii_uppercase() {
                            b'X' => pos.x = v,
                            b'Y' => pos.y = v,
                            b'Z' => pos.z = v,
                            b'E' => e = v,
                            _ => {}
                        }
                    }
                }
                continue;
            }
            "G0" | "G00" | "G1" | "G01" | "G2" | "G02" | "G3" | "G03" => {}
            _ => continue,
        }

        let mut next = pos;
        let mut next_e = e;
        let mut has_e = false;
        let mut i_off = 0.0f32;
        let mut j_off = 0.0f32;
        let mut has_ij = false;

        for w in parts {
            let b = w.as_bytes();
            if b.len() < 2 {
                continue;
            }
            let Ok(v) = w[1..].parse::<f32>() else {
                continue;
            };
            if !v.is_finite() {
                continue;
            }
            match b[0].to_ascii_uppercase() {
                b'X' => next.x = if abs_xyz { v } else { pos.x + v },
                b'Y' => next.y = if abs_xyz { v } else { pos.y + v },
                b'Z' => next.z = if abs_xyz { v } else { pos.z + v },
                b'E' => {
                    next_e = if abs_e { v } else { e + v };
                    has_e = true;
                }
                b'I' => {
                    i_off = v;
                    has_ij = true;
                }
                b'J' => {
                    j_off = v;
                    has_ij = true;
                }
                _ => {}
            }
        }

        let is_extruding = has_e && next_e > e + 1e-5;
        if is_extruding && triangles.len() < MAX_TRIANGLES {
            let is_arc = matches!(cmd.as_str(), "G2" | "G02" | "G3" | "G03") && has_ij;
            if is_arc {
                let cw = matches!(cmd.as_str(), "G2" | "G02");
                emit_arc(&mut triangles, pos, next, i_off, j_off, cw, width, height);
            } else if (next - pos).length_sq() > 1e-6 {
                emit_extrusion_segment(&mut triangles, pos, next, width, height);
            }
        }

        pos = next;
        e = next_e;
    }

    Ok(ThumbnailContent::Mesh(MeshData::new(
        triangles,
        Vec::new(),
        UpAxis::ZUp,
    )?))
}

fn try_extract_gcode_thumbnail(text: &str) -> Option<RgbaImage> {
    let mut best: Option<RgbaImage> = None;
    let mut best_area = 0u64;
    let mut collecting = false;
    let mut b64 = String::new();

    // Scan first 15,000 lines (thumbnails are stored in the header block)
    for line in text.lines().take(15_000) {
        let trimmed = line.trim();
        let low = trimmed.to_ascii_lowercase();
        if !collecting {
            if low.starts_with("; thumbnail begin")
                || low.starts_with("; thumbnail_jpg begin")
                || low.starts_with("; thumbnail_png begin")
            {
                collecting = true;
                b64.clear();
            }
        } else if low.starts_with("; thumbnail end")
            || low.starts_with("; thumbnail_jpg end")
            || low.starts_with("; thumbnail_png end")
        {
            collecting = false;
            if let Ok(decoded) = base64::engine::general_purpose::STANDARD.decode(&b64) {
                if let Some(img) = decode_image_bytes(&decoded) {
                    let area = (img.width as u64) * (img.height as u64);
                    if area > best_area {
                        best_area = area;
                        best = Some(img);
                    }
                }
            }
            b64.clear();
        } else if let Some(rest) = trimmed.strip_prefix(';') {
            let chunk = rest.trim();
            if b64.len() + chunk.len() <= 8 * 1024 * 1024 {
                b64.push_str(chunk);
            } else {
                collecting = false;
                b64.clear();
            }
        } else {
            collecting = false;
            b64.clear();
        }
    }
    best
}

#[allow(clippy::too_many_arguments)]
fn emit_arc(
    out: &mut Vec<Triangle>,
    start: Vec3,
    end: Vec3,
    i_off: f32,
    j_off: f32,
    cw: bool,
    width: f32,
    height: f32,
) {
    let cx = start.x + i_off;
    let cy = start.y + j_off;
    let r = (i_off * i_off + j_off * j_off).sqrt();
    if r < 1e-4 || !r.is_finite() {
        emit_extrusion_segment(out, start, end, width, height);
        return;
    }
    let a0 = (start.y - cy).atan2(start.x - cx);
    let a1 = (end.y - cy).atan2(end.x - cx);
    let mut sweep = a1 - a0;
    if cw {
        if sweep >= 0.0 {
            sweep -= std::f32::consts::TAU;
        }
    } else if sweep <= 0.0 {
        sweep += std::f32::consts::TAU;
    }
    let steps = ((sweep.abs() / std::f32::consts::TAU) * 24.0).ceil().clamp(2.0, 24.0) as usize;
    let mut prev = start;
    for s in 1..=steps {
        if out.len() >= MAX_TRIANGLES {
            break;
        }
        let t = s as f32 / steps as f32;
        let ang = a0 + sweep * t;
        let cur = if s == steps {
            end
        } else {
            Vec3::new(cx + r * ang.cos(), cy + r * ang.sin(), start.z + (end.z - start.z) * t)
        };
        emit_extrusion_segment(out, prev, cur, width, height);
        prev = cur;
    }
}

/// Emits a 3D triangular-roof prism along the extruded toolpath so it has volume
/// from both top and side views (only 4 triangles per segment).
fn emit_extrusion_segment(out: &mut Vec<Triangle>, a: Vec3, b: Vec3, width: f32, height: f32) {
    let dx = b.x - a.x;
    let dy = b.y - a.y;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1e-4 {
        return;
    }
    let nx = -dy / len * (width * 0.5);
    let ny = dx / len * (width * 0.5);
    let side = Vec3::new(nx, ny, 0.0);
    let top = Vec3::new(0.0, 0.0, height);

    let al = a - side;
    let ar = a + side;
    let at = a + top;
    let bl = b - side;
    let br = b + side;
    let bt = b + top;

    for (p, q, r) in [
        (al, bl, bt),
        (al, bt, at),
        (at, bt, br),
        (at, br, ar),
    ] {
        if let Some(t) = Triangle::new(p, q, r) {
            out.push(t);
        }
    }
}
