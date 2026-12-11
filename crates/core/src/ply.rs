use crate::mesh::{add_polygon_fan, MeshData, UpAxis, Vec3, MAX_TRIANGLES};

const MAX_VERTICES: usize = 5_000_000;
const MAX_FACES: usize = 3_000_000;
const MAX_FACE_ARITY: usize = 256;

#[derive(Clone, Copy)]
enum PlyType {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    F32,
    F64,
}

impl PlyType {
    fn parse(s: &str) -> Option<Self> {
        match s {
            "char" | "int8" => Some(Self::I8),
            "uchar" | "uint8" => Some(Self::U8),
            "short" | "int16" => Some(Self::I16),
            "ushort" | "uint16" => Some(Self::U16),
            "int" | "int32" => Some(Self::I32),
            "uint" | "uint32" => Some(Self::U32),
            "float" | "float32" => Some(Self::F32),
            "double" | "float64" => Some(Self::F64),
            _ => None,
        }
    }

    fn size(self) -> usize {
        match self {
            Self::I8 | Self::U8 => 1,
            Self::I16 | Self::U16 => 2,
            Self::I32 | Self::U32 | Self::F32 => 4,
            Self::F64 => 8,
        }
    }
}

struct Prop {
    name: String,
    ty: PlyType,
    list_count_ty: Option<PlyType>,
}

pub fn parse_ply(data: &[u8]) -> Result<MeshData, String> {
    let header_end = find_end_header(data).ok_or_else(|| "Missing PLY end_header.".to_string())?;
    let header_str = std::str::from_utf8(&data[..header_end])
        .map_err(|_| "Invalid UTF-8 in PLY header.".to_string())?;

    let mut format = "";
    let mut vertex_count = 0usize;
    let mut face_count = 0usize;
    let mut current_elem = "";
    let mut vertex_props = Vec::new();
    let mut face_props = Vec::new();

    for line in header_str.lines() {
        let parts: Vec<&str> = line.split_ascii_whitespace().collect();
        if parts.is_empty() {
            continue;
        }
        match parts[0] {
            "format" if parts.len() >= 2 => format = parts[1],
            "element" if parts.len() >= 3 => {
                current_elem = parts[1];
                let n = parts[2]
                    .parse::<usize>()
                    .map_err(|_| "Invalid PLY element count.".to_string())?;
                if current_elem == "vertex" {
                    vertex_count = n;
                } else if current_elem == "face" {
                    face_count = n;
                }
            }
            "property" if parts.len() >= 3 => {
                let prop = if parts[1] == "list" && parts.len() >= 5 {
                    Prop {
                        name: parts[4].to_string(),
                        ty: PlyType::parse(parts[3]).ok_or("Unsupported PLY list type.")?,
                        list_count_ty: Some(
                            PlyType::parse(parts[2]).ok_or("Unsupported PLY count type.")?,
                        ),
                    }
                } else {
                    Prop {
                        name: parts[2].to_string(),
                        ty: PlyType::parse(parts[1]).ok_or("Unsupported PLY property type.")?,
                        list_count_ty: None,
                    }
                };
                if current_elem == "vertex" {
                    vertex_props.push(prop);
                } else if current_elem == "face" {
                    face_props.push(prop);
                }
            }
            _ => {}
        }
    }

    if vertex_count == 0 || vertex_count > MAX_VERTICES {
        return Err("PLY vertex count out of bounds.".to_string());
    }
    if face_count > MAX_FACES {
        return Err("PLY face count out of bounds.".to_string());
    }

    let body = &data[header_end..];
    match format {
        "ascii" => parse_ascii(body, vertex_count, face_count, &vertex_props, &face_props),
        "binary_little_endian" => {
            parse_binary(body, vertex_count, face_count, &vertex_props, &face_props, false)
        }
        "binary_big_endian" => {
            parse_binary(body, vertex_count, face_count, &vertex_props, &face_props, true)
        }
        _ => Err(format!("Unsupported PLY format: {format}")),
    }
}

fn find_end_header(data: &[u8]) -> Option<usize> {
    let limit = data.len().min(1024 * 1024);
    let needle = b"end_header";
    let mut pos = 0;
    while pos + needle.len() <= limit {
        if &data[pos..pos + needle.len()] == needle {
            let mut end = pos + needle.len();
            if end < limit && data[end] == b'\r' {
                end += 1;
            }
            if end < limit && data[end] == b'\n' {
                return Some(end + 1);
            }
        }
        pos += 1;
    }
    None
}

fn parse_ascii(
    body: &[u8],
    vertex_count: usize,
    face_count: usize,
    vprops: &[Prop],
    fprops: &[Prop],
) -> Result<MeshData, String> {
    let text = std::str::from_utf8(body).map_err(|_| "Invalid UTF-8 in ASCII PLY.".to_string())?;
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());

    let mut vertices = Vec::with_capacity(vertex_count.min(65536));
    for _ in 0..vertex_count {
        let line = lines.next().ok_or("Unexpected EOF in PLY vertices.")?;
        let toks: Vec<&str> = line.split_ascii_whitespace().collect();
        let mut cursor = 0usize;
        let (mut x, mut y, mut z) = (0.0f32, 0.0f32, 0.0f32);
        for p in vprops {
            if p.list_count_ty.is_some() {
                let n = toks.get(cursor).and_then(|s| s.parse::<usize>().ok()).unwrap_or(0);
                cursor = cursor.saturating_add(1 + n);
            } else {
                let v = toks.get(cursor).and_then(|s| s.parse::<f32>().ok()).unwrap_or(0.0);
                cursor += 1;
                match p.name.as_str() {
                    "x" => x = v,
                    "y" => y = v,
                    "z" => z = v,
                    _ => {}
                }
            }
        }
        vertices.push(Vec3::new(x, y, z));
    }

    let mut triangles = Vec::new();
    let mut face_buf = Vec::with_capacity(8);
    for _ in 0..face_count {
        if triangles.len() >= MAX_TRIANGLES {
            break;
        }
        let Some(line) = lines.next() else {
            break;
        };
        let toks: Vec<&str> = line.split_ascii_whitespace().collect();
        let mut cursor = 0usize;
        for p in fprops {
            if p.list_count_ty.is_some() {
                let Some(cnt) = toks.get(cursor).and_then(|s| s.parse::<usize>().ok()) else {
                    break;
                };
                cursor += 1;
                if cnt > MAX_FACE_ARITY {
                    cursor = cursor.saturating_add(cnt);
                    continue;
                }
                let is_idx = p.name == "vertex_indices" || p.name == "vertex_index";
                face_buf.clear();
                for _ in 0..cnt {
                    if let Some(idx) = toks.get(cursor).and_then(|s| s.parse::<usize>().ok()) {
                        if is_idx && idx < vertices.len() {
                            face_buf.push(idx);
                        }
                    }
                    cursor += 1;
                }
                if is_idx {
                    add_polygon_fan(&mut triangles, &vertices, &face_buf);
                }
            } else {
                cursor += 1;
            }
        }
    }

    MeshData::new(triangles, Vec::new(), UpAxis::YUp)
}

fn read_num(data: &[u8], offset: &mut usize, ty: PlyType, big_endian: bool) -> Option<f64> {
    let sz = ty.size();
    let slice = data.get(*offset..*offset + sz)?;
    *offset += sz;
    let val = match ty {
        PlyType::I8 => (slice[0] as i8) as f64,
        PlyType::U8 => slice[0] as f64,
        PlyType::I16 => {
            let b: [u8; 2] = slice.try_into().ok()?;
            (if big_endian { i16::from_be_bytes(b) } else { i16::from_le_bytes(b) }) as f64
        }
        PlyType::U16 => {
            let b: [u8; 2] = slice.try_into().ok()?;
            (if big_endian { u16::from_be_bytes(b) } else { u16::from_le_bytes(b) }) as f64
        }
        PlyType::I32 => {
            let b: [u8; 4] = slice.try_into().ok()?;
            (if big_endian { i32::from_be_bytes(b) } else { i32::from_le_bytes(b) }) as f64
        }
        PlyType::U32 => {
            let b: [u8; 4] = slice.try_into().ok()?;
            (if big_endian { u32::from_be_bytes(b) } else { u32::from_le_bytes(b) }) as f64
        }
        PlyType::F32 => {
            let b: [u8; 4] = slice.try_into().ok()?;
            (if big_endian { f32::from_be_bytes(b) } else { f32::from_le_bytes(b) }) as f64
        }
        PlyType::F64 => {
            let b: [u8; 8] = slice.try_into().ok()?;
            if big_endian { f64::from_be_bytes(b) } else { f64::from_le_bytes(b) }
        }
    };
    Some(val)
}

fn parse_binary(
    body: &[u8],
    vertex_count: usize,
    face_count: usize,
    vprops: &[Prop],
    fprops: &[Prop],
    big_endian: bool,
) -> Result<MeshData, String> {
    let mut off = 0usize;
    let mut vertices = Vec::with_capacity(vertex_count.min(65536));
    for _ in 0..vertex_count {
        let (mut x, mut y, mut z) = (0.0f32, 0.0f32, 0.0f32);
        for p in vprops {
            if let Some(cty) = p.list_count_ty {
                let cnt = read_num(body, &mut off, cty, big_endian)
                    .ok_or("Unexpected EOF in binary PLY.")? as isize;
                if cnt < 0 || cnt as usize > MAX_FACE_ARITY {
                    return Err("Invalid PLY list length.".to_string());
                }
                let skip = (cnt as usize).saturating_mul(p.ty.size());
                off = off.checked_add(skip).filter(|&o| o <= body.len()).ok_or("EOF")?;
            } else {
                let v = read_num(body, &mut off, p.ty, big_endian)
                    .ok_or("Unexpected EOF in binary PLY.")? as f32;
                match p.name.as_str() {
                    "x" => x = v,
                    "y" => y = v,
                    "z" => z = v,
                    _ => {}
                }
            }
        }
        vertices.push(Vec3::new(x, y, z));
    }

    let mut triangles = Vec::new();
    let mut face_buf = Vec::with_capacity(8);
    for _ in 0..face_count {
        if triangles.len() >= MAX_TRIANGLES {
            break;
        }
        for p in fprops {
            if let Some(cty) = p.list_count_ty {
                let Some(raw_cnt) = read_num(body, &mut off, cty, big_endian) else {
                    break;
                };
                let cnt = raw_cnt as isize;
                if cnt < 0 || cnt as usize > MAX_FACE_ARITY {
                    return Err("Invalid PLY face list length.".to_string());
                }
                let is_idx = p.name == "vertex_indices" || p.name == "vertex_index";
                face_buf.clear();
                for _ in 0..(cnt as usize) {
                    let Some(v) = read_num(body, &mut off, p.ty, big_endian) else {
                        break;
                    };
                    if is_idx && v >= 0.0 && (v as usize) < vertices.len() {
                        face_buf.push(v as usize);
                    }
                }
                if is_idx {
                    add_polygon_fan(&mut triangles, &vertices, &face_buf);
                }
            } else {
                let _ = read_num(body, &mut off, p.ty, big_endian);
            }
        }
    }

    MeshData::new(triangles, Vec::new(), UpAxis::YUp)
}
