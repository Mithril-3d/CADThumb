use crate::detect::looks_like_binary_stl;
use crate::mesh::{MeshData, Triangle, UpAxis, Vec3, MAX_TRIANGLES};

pub fn parse_stl(data: &[u8]) -> Result<MeshData, String> {
    if data.len() < 15 {
        return Err("File is too small to be a valid STL.".to_string());
    }
    if looks_like_binary_stl(data) {
        parse_binary_stl(data)
    } else {
        parse_ascii_stl(data).or_else(|_| {
            // Fallback: some binary STLs start with "solid" in their 80-byte header
            // and have mismatched length; attempt binary parse if size >= 84.
            if data.len() >= 84 {
                parse_binary_stl(data)
            } else {
                Err("Failed to parse STL.".to_string())
            }
        })
    }
}

fn parse_binary_stl(data: &[u8]) -> Result<MeshData, String> {
    if data.len() < 84 {
        return Err("Binary STL header is truncated.".to_string());
    }
    let declared = u32::from_le_bytes([data[80], data[81], data[82], data[83]]) as usize;
    let available = (data.len() - 84) / 50;
    let count = declared.min(available).min(MAX_TRIANGLES);
    if count == 0 {
        return Err("Binary STL contains no triangles.".to_string());
    }

    // No destructive stride/reservoir sampling! Keep all triangles so meshes never develop holes.
    let mut triangles = Vec::with_capacity(count);
    let mut offset = 84;
    for _ in 0..count {
        let chunk = &data[offset..offset + 50];
        offset += 50;
        let normal = read_vec3(&chunk[0..12]);
        let a = read_vec3(&chunk[12..24]);
        let b = read_vec3(&chunk[24..36]);
        let c = read_vec3(&chunk[36..48]);
        if let Some(tri) = Triangle::with_normal(a, b, c, normal) {
            triangles.push(tri);
        }
    }
    MeshData::new(triangles, Vec::new(), UpAxis::ZUp)
}

#[inline]
fn read_vec3(b: &[u8]) -> Vec3 {
    Vec3::new(
        f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
        f32::from_le_bytes([b[4], b[5], b[6], b[7]]),
        f32::from_le_bytes([b[8], b[9], b[10], b[11]]),
    )
}

fn parse_ascii_stl(data: &[u8]) -> Result<MeshData, String> {
    let text = std::str::from_utf8(data).map_err(|_| "ASCII STL is not valid UTF-8.".to_string())?;
    let mut triangles = Vec::new();
    let mut verts = [Vec3::ZERO; 3];
    let mut v_idx = 0usize;

    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.len() < 7 {
            continue;
        }
        if !trimmed.as_bytes()[..6].eq_ignore_ascii_case(b"vertex") {
            continue;
        }
        let mut iter = trimmed[6..].split_ascii_whitespace();
        let (Some(xs), Some(ys), Some(zs)) = (iter.next(), iter.next(), iter.next()) else {
            continue;
        };
        let (Ok(x), Ok(y), Ok(z)) = (xs.parse::<f32>(), ys.parse::<f32>(), zs.parse::<f32>()) else {
            continue;
        };
        verts[v_idx] = Vec3::new(x, y, z);
        v_idx += 1;
        if v_idx == 3 {
            v_idx = 0;
            if let Some(tri) = Triangle::new(verts[0], verts[1], verts[2]) {
                triangles.push(tri);
                if triangles.len() >= MAX_TRIANGLES {
                    break;
                }
            }
        }
    }
    MeshData::new(triangles, Vec::new(), UpAxis::ZUp)
}
