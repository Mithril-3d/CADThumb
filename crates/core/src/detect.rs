use std::io::Cursor;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileFormat {
    Stl,
    ThreeMf,
    ZipPreview, // .sc (SolidCraft), .fcstd (FreeCAD), .f3d (Fusion 360)
    Step,
    Obj,
    Ply,
    Amf,
    Off,
    GCode,
    Bgcode,
    Gltf, // .glb, .gltf, .vrm
    Blend,
    Dxf,
    Compound,
}

pub fn detect_by_extension(ext: &str) -> Option<FileFormat> {
    match ext.trim_start_matches('.').to_ascii_lowercase().as_str() {
        "stl" => Some(FileFormat::Stl),
        "3mf" => Some(FileFormat::ThreeMf),
        "sc" | "fcstd" | "f3d" => Some(FileFormat::ZipPreview),
        "step" | "stp" => Some(FileFormat::Step),
        "obj" => Some(FileFormat::Obj),
        "ply" => Some(FileFormat::Ply),
        "amf" => Some(FileFormat::Amf),
        "off" => Some(FileFormat::Off),
        "gcode" | "gco" => Some(FileFormat::GCode),
        "bgcode" => Some(FileFormat::Bgcode),
        "glb" | "gltf" | "vrm" => Some(FileFormat::Gltf),
        "blend" => Some(FileFormat::Blend),
        "dxf" => Some(FileFormat::Dxf),
        "sldprt" | "sdlprt" | "sldasm" | "slddrw" | "prtdot" | "asmdot" | "drwdot" | "eprt"
        | "easm" | "edrw" => Some(FileFormat::Compound),
        _ => None,
    }
}

pub fn detect_from_bytes(data: &[u8]) -> FileFormat {
    // 1. Binary magic signatures
    if data.len() >= 8 && data[..8] == [0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1] {
        return FileFormat::Compound;
    }
    if data.len() >= 10 && &data[..4] == b"GCDE" {
        return FileFormat::Bgcode;
    }
    if data.len() >= 12 && &data[..4] == b"glTF" {
        return FileFormat::Gltf;
    }
    if data.len() >= 12 && &data[..7] == b"BLENDER" {
        return FileFormat::Blend;
    }
    if data.len() >= 2 && data[0] == 0x1F && data[1] == 0x8B {
        // Gzip-compressed .blend
        return FileFormat::Blend;
    }
    if data.len() >= 4 && data[..4] == [b'P', b'K', 0x03, 0x04] {
        return classify_zip_archive(data);
    }

    // 2. Text-based signatures
    let prefix_len = data.len().min(32 * 1024);
    let prefix = &data[..prefix_len];
    let text = String::from_utf8_lossy(prefix);
    let trimmed = text.trim_start_matches(['\u{feff}', ' ', '\t', '\r', '\n']);

    if trimmed.len() >= 12 && trimmed[..12].eq_ignore_ascii_case("ISO-10303-21") {
        return FileFormat::Step;
    }
    if trimmed.starts_with("ply\n") || trimmed.starts_with("ply\r") {
        return FileFormat::Ply;
    }
    if trimmed.starts_with("OFF\n")
        || trimmed.starts_with("OFF\r")
        || trimmed.starts_with("OFF ")
        || trimmed.starts_with("COFF")
    {
        return FileFormat::Off;
    }
    if trimmed.contains("<amf") || trimmed.contains("<AMF") {
        return FileFormat::Amf;
    }
    if trimmed.starts_with('{') && trimmed.contains("\"asset\"") && trimmed.contains("\"meshes\"") {
        return FileFormat::Gltf;
    }
    if trimmed.contains("SECTION") && (trimmed.contains("ENTITIES") || trimmed.contains("AC10")) {
        return FileFormat::Dxf;
    }

    // 3. Binary STL check (allow trailing padding/metadata up to 4096 bytes)
    if looks_like_binary_stl(data) {
        return FileFormat::Stl;
    }

    if trimmed.len() >= 5
        && trimmed[..5].eq_ignore_ascii_case("solid")
        && (text.contains("facet") || text.contains("FACET"))
    {
        return FileFormat::Stl;
    }

    let mut has_obj_vertex = false;
    let mut has_gcode = false;
    for line in trimmed.lines().take(500) {
        let l = line.trim_start();
        if let Some(rest) = l.strip_prefix("v ") {
            // Valid "v x y z" line is sufficient even for huge OBJ files where "f " appears past 64 KB
            let mut it = rest.split_ascii_whitespace();
            if it.next().and_then(|s| s.parse::<f32>().ok()).is_some()
                && it.next().and_then(|s| s.parse::<f32>().ok()).is_some()
                && it.next().and_then(|s| s.parse::<f32>().ok()).is_some()
            {
                has_obj_vertex = true;
            }
        } else if l.starts_with("G0 ")
            || l.starts_with("G1 ")
            || l.starts_with("G00 ")
            || l.starts_with("G01 ")
            || l.starts_with("G0\t")
            || l.starts_with("G1\t")
            || l.starts_with("M82")
            || l.starts_with("M83")
            || l.starts_with("; thumbnail begin")
        {
            has_gcode = true;
        }
    }
    if has_obj_vertex {
        return FileFormat::Obj;
    }
    if has_gcode {
        return FileFormat::GCode;
    }

    FileFormat::Stl
}

/// Distinguishes 3MF archives from ZIP-based CAD archives (.sc, .fcstd, .f3d)
/// when Explorer invokes IInitializeWithStream without a filename.
fn classify_zip_archive(data: &[u8]) -> FileFormat {
    if let Ok(mut zip) = zip::ZipArchive::new(Cursor::new(data)) {
        for i in 0..zip.len().min(64) {
            if let Ok(entry) = zip.by_index(i) {
                let low = entry.name().to_ascii_lowercase();
                if low.ends_with(".model") {
                    return FileFormat::ThreeMf;
                }
                if low == "cache/thumbnail.png"
                    || low == "thumbnails/thumbnail.png"
                    || low == "document.json"
                    || low == "document.xml"
                {
                    return FileFormat::ZipPreview;
                }
            }
        }
    }
    FileFormat::ThreeMf
}

pub fn looks_like_binary_stl(data: &[u8]) -> bool {
    if data.len() < 84 {
        return false;
    }
    let count = u32::from_le_bytes([data[80], data[81], data[82], data[83]]) as u64;
    if count == 0 {
        return false;
    }
    let expected = 84u64.saturating_add(count.saturating_mul(50));
    let actual = data.len() as u64;
    if actual == expected {
        return true;
    }
    if actual > expected && (actual - expected) <= 4096 {
        let head = &data[..data.len().min(256)];
        let is_ascii = head.starts_with(b"solid")
            && head
                .windows(5)
                .any(|w| w.eq_ignore_ascii_case(b"facet"));
        return !is_ascii;
    }
    false
}
