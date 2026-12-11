use crate::mesh::{add_polygon_fan, MeshData, UpAxis, Vec3, MAX_TRIANGLES};

const MAX_VERTICES: usize = 5_000_000;
const MAX_FACES: usize = 3_000_000;
const MAX_FACE_ARITY: usize = 256;

pub fn parse_off(data: &[u8]) -> Result<MeshData, String> {
    let text = std::str::from_utf8(data).map_err(|_| "OFF file is not valid UTF-8.".to_string())?;
    let mut tokens = text
        .lines()
        .map(|line| line.split('#').next().unwrap_or(""))
        .flat_map(|line| line.split_ascii_whitespace());

    let header = tokens.next().ok_or("Empty OFF file.")?;
    if !header.eq_ignore_ascii_case("OFF") && !header.eq_ignore_ascii_case("COFF") {
        return Err("Missing OFF header.".to_string());
    }

    let v_count: usize = tokens
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or("Invalid OFF vertex count.")?;
    let f_count: usize = tokens
        .next()
        .and_then(|s| s.parse().ok())
        .ok_or("Invalid OFF face count.")?;
    let _e_count = tokens.next().ok_or("Missing OFF edge count.")?;

    if v_count == 0 || v_count > MAX_VERTICES || f_count > MAX_FACES {
        return Err("OFF vertex/face count out of bounds.".to_string());
    }

    let mut vertices = Vec::with_capacity(v_count.min(65536));
    for _ in 0..v_count {
        let x: f32 = tokens.next().and_then(|s| s.parse().ok()).ok_or("EOF")?;
        let y: f32 = tokens.next().and_then(|s| s.parse().ok()).ok_or("EOF")?;
        let z: f32 = tokens.next().and_then(|s| s.parse().ok()).ok_or("EOF")?;
        vertices.push(Vec3::new(x, y, z));
    }

    let mut triangles = Vec::new();
    let mut face_buf = Vec::with_capacity(8);
    for _ in 0..f_count {
        if triangles.len() >= MAX_TRIANGLES {
            break;
        }
        let Some(cnt) = tokens.next().and_then(|s| s.parse::<usize>().ok()) else {
            break;
        };
        if cnt > MAX_FACE_ARITY {
            return Err("OFF face arity exceeds safety limit.".to_string());
        }
        face_buf.clear();
        for _ in 0..cnt {
            if let Some(idx) = tokens.next().and_then(|s| s.parse::<usize>().ok()) {
                if idx < vertices.len() {
                    face_buf.push(idx);
                }
            }
        }
        add_polygon_fan(&mut triangles, &vertices, &face_buf);
    }

    MeshData::new(triangles, Vec::new(), UpAxis::YUp)
}
