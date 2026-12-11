use crate::mesh::{add_polygon_fan, MeshData, UpAxis, Vec3, MAX_TRIANGLES};

pub fn parse_obj(data: &[u8]) -> Result<MeshData, String> {
    let text = std::str::from_utf8(data).map_err(|_| "OBJ file is not valid UTF-8.".to_string())?;
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    let mut face_buf = Vec::with_capacity(8);

    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("v ") {
            let mut it = rest.split_ascii_whitespace();
            let (Some(xs), Some(ys), Some(zs)) = (it.next(), it.next(), it.next()) else {
                continue;
            };
            if let (Ok(x), Ok(y), Ok(z)) = (xs.parse::<f32>(), ys.parse::<f32>(), zs.parse::<f32>())
            {
                if vertices.len() < MAX_TRIANGLES * 3 {
                    vertices.push(Vec3::new(x, y, z));
                }
            }
        } else if let Some(rest) = trimmed.strip_prefix("f ") {
            if triangles.len() >= MAX_TRIANGLES {
                break;
            }
            face_buf.clear();
            let vlen = vertices.len() as isize;
            for tok in rest.split_ascii_whitespace() {
                let idx_str = tok.split('/').next().unwrap_or("");
                let Ok(raw) = idx_str.parse::<isize>() else {
                    continue;
                };
                let resolved = if raw < 0 { vlen + raw } else { raw - 1 };
                if resolved >= 0 && resolved < vlen {
                    face_buf.push(resolved as usize);
                }
            }
            add_polygon_fan(&mut triangles, &vertices, &face_buf);
        }
    }

    MeshData::new(triangles, Vec::new(), UpAxis::YUp)
}
