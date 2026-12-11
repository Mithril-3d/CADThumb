use std::f32::consts::TAU;

use crate::mesh::{
    LineSegment, MeshData, Triangle, UpAxis, Vec3, MAX_SEGMENTS, MAX_TRIANGLES,
};

/// Parses ASCII AutoCAD DXF (.dxf) ENTITIES section:
/// - `3DFACE` -> solid triangles
/// - `LINE`, `LWPOLYLINE`, `CIRCLE`, `ARC` -> wireframe segments
pub fn parse_dxf(data: &[u8]) -> Result<MeshData, String> {
    let text = String::from_utf8_lossy(data);
    let mut lines = text.lines();

    let mut pairs: Vec<(i32, &str)> = Vec::new();
    while let (Some(code_s), Some(val_s)) = (lines.next(), lines.next()) {
        if let Ok(code) = code_s.trim().parse::<i32>() {
            pairs.push((code, val_s.trim()));
        }
    }

    let mut triangles = Vec::new();
    let mut segments = Vec::new();

    let mut in_entities = false;
    let mut i = 0usize;
    while i < pairs.len() {
        let (code, val) = pairs[i];
        if code == 0 && val.eq_ignore_ascii_case("SECTION") {
            if i + 1 < pairs.len()
                && pairs[i + 1].0 == 2
                && pairs[i + 1].1.eq_ignore_ascii_case("ENTITIES")
            {
                in_entities = true;
                i += 2;
                continue;
            }
        } else if code == 0 && val.eq_ignore_ascii_case("ENDSEC") {
            in_entities = false;
            i += 1;
            continue;
        }

        if !in_entities || code != 0 {
            i += 1;
            continue;
        }

        let entity = val;
        i += 1;
        let start = i;
        while i < pairs.len() && pairs[i].0 != 0 {
            i += 1;
        }
        let body = &pairs[start..i];

        if entity.eq_ignore_ascii_case("LINE") && segments.len() < MAX_SEGMENTS {
            let (mut x0, mut y0, mut z0) = (0.0f32, 0.0f32, 0.0f32);
            let (mut x1, mut y1, mut z1) = (0.0f32, 0.0f32, 0.0f32);
            for &(c, v) in body {
                let Ok(n) = v.parse::<f32>() else { continue };
                match c {
                    10 => x0 = n,
                    20 => y0 = n,
                    30 => z0 = n,
                    11 => x1 = n,
                    21 => y1 = n,
                    31 => z1 = n,
                    _ => {}
                }
            }
            let a = Vec3::new(x0, y0, z0);
            let b = Vec3::new(x1, y1, z1);
            if (b - a).length_sq() > 1e-10 {
                segments.push(LineSegment { a, b });
            }
        } else if entity.eq_ignore_ascii_case("3DFACE") && triangles.len() < MAX_TRIANGLES {
            let mut pts = [Vec3::ZERO; 4];
            let mut has3 = false;
            for &(c, v) in body {
                let Ok(n) = v.parse::<f32>() else { continue };
                match c {
                    10 => pts[0].x = n,
                    20 => pts[0].y = n,
                    30 => pts[0].z = n,
                    11 => pts[1].x = n,
                    21 => pts[1].y = n,
                    31 => pts[1].z = n,
                    12 => pts[2].x = n,
                    22 => pts[2].y = n,
                    32 => pts[2].z = n,
                    13 => {
                        pts[3].x = n;
                        has3 = true;
                    }
                    23 => {
                        pts[3].y = n;
                        has3 = true;
                    }
                    33 => {
                        pts[3].z = n;
                        has3 = true;
                    }
                    _ => {}
                }
            }
            if let Some(t) = Triangle::new(pts[0], pts[1], pts[2]) {
                triangles.push(t);
            }
            if has3 && (pts[3] - pts[2]).length_sq() > 1e-10 {
                if let Some(t) = Triangle::new(pts[0], pts[2], pts[3]) {
                    triangles.push(t);
                }
            }
        } else if entity.eq_ignore_ascii_case("LWPOLYLINE") && segments.len() < MAX_SEGMENTS {
            let mut verts: Vec<Vec3> = Vec::new();
            let mut closed = false;
            let mut cur_x: Option<f32> = None;
            let mut elev = 0.0f32;
            for &(c, v) in body {
                match c {
                    70 => {
                        if let Ok(flags) = v.parse::<i32>() {
                            closed = (flags & 1) != 0;
                        }
                    }
                    38 => {
                        if let Ok(z) = v.parse::<f32>() {
                            elev = z;
                        }
                    }
                    10 => {
                        if let Ok(x) = v.parse::<f32>() {
                            cur_x = Some(x);
                        }
                    }
                    20 => {
                        if let (Some(x), Ok(y)) = (cur_x.take(), v.parse::<f32>()) {
                            verts.push(Vec3::new(x, y, elev));
                        }
                    }
                    _ => {}
                }
            }
            for w in verts.windows(2) {
                if segments.len() < MAX_SEGMENTS {
                    segments.push(LineSegment { a: w[0], b: w[1] });
                }
            }
            if closed && verts.len() >= 3 && segments.len() < MAX_SEGMENTS {
                segments.push(LineSegment {
                    a: *verts.last().unwrap(),
                    b: verts[0],
                });
            }
        } else if (entity.eq_ignore_ascii_case("CIRCLE") || entity.eq_ignore_ascii_case("ARC"))
            && segments.len() < MAX_SEGMENTS
        {
            let is_arc = entity.eq_ignore_ascii_case("ARC");
            let (mut cx, mut cy, mut cz, mut r) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            let (mut a0, mut a1) = (0.0f32, 360.0f32);
            for &(c, v) in body {
                let Ok(n) = v.parse::<f32>() else { continue };
                match c {
                    10 => cx = n,
                    20 => cy = n,
                    30 => cz = n,
                    40 => r = n,
                    50 => a0 = n,
                    51 => a1 = n,
                    _ => {}
                }
            }
            if r > 1e-6 && r.is_finite() {
                let start_rad = a0.to_radians();
                let mut sweep = if is_arc {
                    (a1 - a0).to_radians()
                } else {
                    TAU
                };
                if is_arc && sweep <= 0.0 {
                    sweep += TAU;
                }
                let steps = ((sweep.abs() / TAU) * 32.0).ceil().clamp(4.0, 32.0) as usize;
                let mut prev = Vec3::new(cx + r * start_rad.cos(), cy + r * start_rad.sin(), cz);
                for s in 1..=steps {
                    if segments.len() >= MAX_SEGMENTS {
                        break;
                    }
                    let ang = start_rad + sweep * (s as f32 / steps as f32);
                    let cur = Vec3::new(cx + r * ang.cos(), cy + r * ang.sin(), cz);
                    segments.push(LineSegment { a: prev, b: cur });
                    prev = cur;
                }
            }
        }
    }

    MeshData::new(triangles, segments, UpAxis::ZUp)
}
