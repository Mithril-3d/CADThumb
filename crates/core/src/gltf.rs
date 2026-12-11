use std::collections::HashMap;

use base64::Engine as _;

use crate::mesh::{Mat4, MeshData, Triangle, UpAxis, Vec3, MAX_TRIANGLES};

#[derive(Debug)]
#[allow(dead_code)]
enum Value {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Value>),
    Obj(HashMap<String, Value>),
}

impl Value {
    fn get(&self, key: &str) -> Option<&Value> {
        match self {
            Value::Obj(m) => m.get(key),
            _ => None,
        }
    }
    fn as_array(&self) -> Option<&Vec<Value>> {
        match self {
            Value::Arr(v) => Some(v),
            _ => None,
        }
    }
    fn as_str(&self) -> Option<&str> {
        match self {
            Value::Str(s) => Some(s),
            _ => None,
        }
    }
    fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Num(n) => Some(*n),
            _ => None,
        }
    }
    fn as_u64(&self) -> Option<u64> {
        match self {
            Value::Num(n) if *n >= 0.0 && n.is_finite() => Some(*n as u64),
            _ => None,
        }
    }
}

struct JsonParser<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> JsonParser<'a> {
    fn skip_ws(&mut self) {
        while self.i < self.b.len() && self.b[self.i].is_ascii_whitespace() {
            self.i += 1;
        }
    }

    fn parse_val(&mut self, depth: usize) -> Option<Value> {
        if depth > 64 {
            return None;
        }
        self.skip_ws();
        let &ch = self.b.get(self.i)?;
        match ch {
            b'{' => self.parse_obj(depth + 1),
            b'[' => self.parse_arr(depth + 1),
            b'"' => self.parse_str().map(Value::Str),
            b't' => {
                if self.b.get(self.i..self.i + 4) == Some(b"true") {
                    self.i += 4;
                    Some(Value::Bool(true))
                } else {
                    None
                }
            }
            b'f' => {
                if self.b.get(self.i..self.i + 5) == Some(b"false") {
                    self.i += 5;
                    Some(Value::Bool(false))
                } else {
                    None
                }
            }
            b'n' => {
                if self.b.get(self.i..self.i + 4) == Some(b"null") {
                    self.i += 4;
                    Some(Value::Null)
                } else {
                    None
                }
            }
            b'-' | b'0'..=b'9' => self.parse_num().map(Value::Num),
            _ => None,
        }
    }

    fn parse_obj(&mut self, depth: usize) -> Option<Value> {
        self.i += 1;
        let mut map = HashMap::new();
        self.skip_ws();
        if self.b.get(self.i) == Some(&b'}') {
            self.i += 1;
            return Some(Value::Obj(map));
        }
        loop {
            self.skip_ws();
            let k = self.parse_str()?;
            self.skip_ws();
            if self.b.get(self.i) != Some(&b':') {
                return None;
            }
            self.i += 1;
            let v = self.parse_val(depth)?;
            map.insert(k, v);
            self.skip_ws();
            match self.b.get(self.i) {
                Some(&b',') => self.i += 1,
                Some(&b'}') => {
                    self.i += 1;
                    return Some(Value::Obj(map));
                }
                _ => return None,
            }
        }
    }

    fn parse_arr(&mut self, depth: usize) -> Option<Value> {
        self.i += 1;
        let mut arr = Vec::new();
        self.skip_ws();
        if self.b.get(self.i) == Some(&b']') {
            self.i += 1;
            return Some(Value::Arr(arr));
        }
        loop {
            arr.push(self.parse_val(depth)?);
            self.skip_ws();
            match self.b.get(self.i) {
                Some(&b',') => self.i += 1,
                Some(&b']') => {
                    self.i += 1;
                    return Some(Value::Arr(arr));
                }
                _ => return None,
            }
        }
    }

    fn parse_str(&mut self) -> Option<String> {
        if self.b.get(self.i) != Some(&b'"') {
            return None;
        }
        self.i += 1;
        let mut out = Vec::new();
        while self.i < self.b.len() {
            let ch = self.b[self.i];
            self.i += 1;
            if ch == b'"' {
                return String::from_utf8(out).ok();
            }
            if ch == b'\\' {
                let esc = *self.b.get(self.i)?;
                self.i += 1;
                match esc {
                    b'"' | b'\\' | b'/' => out.push(esc),
                    b'n' => out.push(b'\n'),
                    b'r' => out.push(b'\r'),
                    b't' => out.push(b'\t'),
                    b'u' => {
                        self.i = (self.i + 4).min(self.b.len());
                    }
                    _ => out.push(esc),
                }
            } else {
                out.push(ch);
            }
        }
        None
    }

    fn parse_num(&mut self) -> Option<f64> {
        let start = self.i;
        while self.i < self.b.len()
            && matches!(
                self.b[self.i],
                b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E'
            )
        {
            self.i += 1;
        }
        std::str::from_utf8(&self.b[start..self.i]).ok()?.parse().ok()
    }
}

fn parse_json(bytes: &[u8]) -> Option<Value> {
    JsonParser { b: bytes, i: 0 }.parse_val(0)
}

/// Parses glTF 2.0 binary (.glb, .vrm) and self-contained JSON (.gltf with data URIs).
pub fn parse_gltf(data: &[u8]) -> Result<MeshData, String> {
    let (json_bytes, bin_chunk): (&[u8], Option<&[u8]>) =
        if data.len() >= 12 && &data[0..4] == b"glTF" {
            parse_glb_chunks(data)?
        } else {
            (data, None)
        };

    let root = parse_json(json_bytes).ok_or_else(|| "Invalid glTF JSON.".to_string())?;

    // Resolve buffers (GLB binary chunk or base64 data: URIs)
    let mut buffers: Vec<Vec<u8>> = Vec::new();
    if let Some(bufs) = root.get("buffers").and_then(|v| v.as_array()) {
        for (idx, b) in bufs.iter().enumerate() {
            if let Some(uri) = b.get("uri").and_then(|u| u.as_str()) {
                if let Some(comma) = uri.find(";base64,") {
                    let b64 = &uri[comma + 8..];
                    let decoded = base64::engine::general_purpose::STANDARD
                        .decode(b64)
                        .unwrap_or_default();
                    buffers.push(decoded);
                } else {
                    buffers.push(Vec::new());
                }
            } else if idx == 0 {
                buffers.push(bin_chunk.map(|s| s.to_vec()).unwrap_or_default());
            } else {
                buffers.push(Vec::new());
            }
        }
    } else if let Some(bin) = bin_chunk {
        buffers.push(bin.to_vec());
    }

    let buffer_views = root
        .get("bufferViews")
        .and_then(|v| v.as_array())
        .map(|a| a.as_slice())
        .unwrap_or(&[]);
    let accessors = root
        .get("accessors")
        .and_then(|v| v.as_array())
        .map(|a| a.as_slice())
        .unwrap_or(&[]);
    let meshes = root
        .get("meshes")
        .and_then(|v| v.as_array())
        .map(|a| a.as_slice())
        .unwrap_or(&[]);
    let nodes = root
        .get("nodes")
        .and_then(|v| v.as_array())
        .map(|a| a.as_slice())
        .unwrap_or(&[]);

    let mut triangles = Vec::new();

    // Traverse active scene nodes with hierarchical transforms
    let scene_idx = root.get("scene").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let scene_nodes = root
        .get("scenes")
        .and_then(|v| v.as_array())
        .and_then(|s| s.get(scene_idx))
        .and_then(|sc| sc.get("nodes"))
        .and_then(|n| n.as_array());

    if let Some(root_nodes) = scene_nodes {
        for n in root_nodes {
            if let Some(ni) = n.as_u64() {
                visit_node(
                    ni as usize,
                    Mat4::IDENTITY,
                    0,
                    nodes,
                    meshes,
                    accessors,
                    buffer_views,
                    &buffers,
                    &mut triangles,
                );
            }
        }
    }

    // Fallback: if scene graph emitted nothing, emit all meshes directly
    if triangles.is_empty() {
        for mesh in meshes {
            emit_mesh(
                mesh,
                Mat4::IDENTITY,
                accessors,
                buffer_views,
                &buffers,
                &mut triangles,
            );
        }
    }

    MeshData::new(triangles, Vec::new(), UpAxis::YUp)
}

fn parse_glb_chunks(data: &[u8]) -> Result<(&[u8], Option<&[u8]>), String> {
    let mut pos = 12usize;
    let mut json_chunk: Option<&[u8]> = None;
    let mut bin_chunk: Option<&[u8]> = None;

    while pos + 8 <= data.len() {
        let len = u32::from_le_bytes([data[pos], data[pos + 1], data[pos + 2], data[pos + 3]])
            as usize;
        let ty = u32::from_le_bytes([data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]]);
        pos += 8;
        if pos.saturating_add(len) > data.len() {
            break;
        }
        let slice = &data[pos..pos + len];
        pos += len;
        if ty == 0x4E4F534A && json_chunk.is_none() {
            // "JSON"
            json_chunk = Some(slice);
        } else if ty == 0x004E4942 && bin_chunk.is_none() {
            // "BIN\0"
            bin_chunk = Some(slice);
        }
    }

    let json = json_chunk.ok_or("GLB file is missing JSON chunk.")?;
    Ok((json, bin_chunk))
}

#[allow(clippy::too_many_arguments)]
fn visit_node(
    node_idx: usize,
    parent: Mat4,
    depth: usize,
    nodes: &[Value],
    meshes: &[Value],
    accessors: &[Value],
    buffer_views: &[Value],
    buffers: &[Vec<u8>],
    out: &mut Vec<Triangle>,
) {
    if depth > 32 || out.len() >= MAX_TRIANGLES {
        return;
    }
    let Some(node) = nodes.get(node_idx) else {
        return;
    };
    let local = node_transform(node);
    let world = parent.mul_mat(local);

    if let Some(mi) = node.get("mesh").and_then(|v| v.as_u64()) {
        if let Some(mesh) = meshes.get(mi as usize) {
            emit_mesh(mesh, world, accessors, buffer_views, buffers, out);
        }
    }
    if let Some(children) = node.get("children").and_then(|v| v.as_array()) {
        for c in children {
            if let Some(ci) = c.as_u64() {
                visit_node(
                    ci as usize,
                    world,
                    depth + 1,
                    nodes,
                    meshes,
                    accessors,
                    buffer_views,
                    buffers,
                    out,
                );
            }
        }
    }
}

fn node_transform(node: &Value) -> Mat4 {
    if let Some(arr) = node.get("matrix").and_then(|v| v.as_array()) {
        if arr.len() == 16 {
            let mut m = [[0.0f32; 4]; 4];
            for c in 0..4 {
                for r in 0..4 {
                    m[c][r] = arr[c * 4 + r].as_f64().unwrap_or(0.0) as f32;
                }
            }
            return Mat4 { m };
        }
    }

    let t = node
        .get("translation")
        .and_then(|v| v.as_array())
        .filter(|a| a.len() == 3)
        .map(|a| {
            Vec3::new(
                a[0].as_f64().unwrap_or(0.0) as f32,
                a[1].as_f64().unwrap_or(0.0) as f32,
                a[2].as_f64().unwrap_or(0.0) as f32,
            )
        })
        .unwrap_or(Vec3::ZERO);

    let s = node
        .get("scale")
        .and_then(|v| v.as_array())
        .filter(|a| a.len() == 3)
        .map(|a| {
            Vec3::new(
                a[0].as_f64().unwrap_or(1.0) as f32,
                a[1].as_f64().unwrap_or(1.0) as f32,
                a[2].as_f64().unwrap_or(1.0) as f32,
            )
        })
        .unwrap_or(Vec3::new(1.0, 1.0, 1.0));

    let q = node
        .get("rotation")
        .and_then(|v| v.as_array())
        .filter(|a| a.len() == 4)
        .map(|a| {
            [
                a[0].as_f64().unwrap_or(0.0) as f32,
                a[1].as_f64().unwrap_or(0.0) as f32,
                a[2].as_f64().unwrap_or(0.0) as f32,
                a[3].as_f64().unwrap_or(1.0) as f32,
            ]
        })
        .unwrap_or([0.0, 0.0, 0.0, 1.0]);

    // Quaternion to rotation matrix * scale + translation
    let (x, y, z, w) = (q[0], q[1], q[2], q[3]);
    let rx = Vec3::new(
        1.0 - 2.0 * (y * y + z * z),
        2.0 * (x * y + z * w),
        2.0 * (x * z - y * w),
    ) * s.x;
    let ry = Vec3::new(
        2.0 * (x * y - z * w),
        1.0 - 2.0 * (x * x + z * z),
        2.0 * (y * z + x * w),
    ) * s.y;
    let rz = Vec3::new(
        2.0 * (x * z + y * w),
        2.0 * (y * z - x * w),
        1.0 - 2.0 * (x * x + y * y),
    ) * s.z;

    Mat4::from_basis_origin(rx, ry, rz, t)
}

fn emit_mesh(
    mesh: &Value,
    world: Mat4,
    accessors: &[Value],
    buffer_views: &[Value],
    buffers: &[Vec<u8>],
    out: &mut Vec<Triangle>,
) {
    let Some(prims) = mesh.get("primitives").and_then(|v| v.as_array()) else {
        return;
    };
    for prim in prims {
        if out.len() >= MAX_TRIANGLES {
            return;
        }
        let mode = prim.get("mode").and_then(|v| v.as_u64()).unwrap_or(4);
        if !matches!(mode, 4 | 5 | 6) {
            continue;
        }
        let Some(pos_acc_idx) = prim
            .get("attributes")
            .and_then(|a| a.get("POSITION"))
            .and_then(|v| v.as_u64())
        else {
            continue;
        };
        let Some(mut positions) =
            read_vec3_accessor(pos_acc_idx as usize, accessors, buffer_views, buffers)
        else {
            continue;
        };
        for p in &mut positions {
            *p = world.transform_point(*p);
        }

        let indices: Vec<usize> = if let Some(idx_acc) = prim.get("indices").and_then(|v| v.as_u64())
        {
            read_index_accessor(idx_acc as usize, accessors, buffer_views, buffers)
                .unwrap_or_default()
        } else {
            (0..positions.len()).collect()
        };

        match mode {
            4 => {
                // TRIANGLES
                for tri in indices.chunks_exact(3) {
                    if out.len() >= MAX_TRIANGLES {
                        break;
                    }
                    if let (Some(&a), Some(&b), Some(&c)) = (
                        positions.get(tri[0]),
                        positions.get(tri[1]),
                        positions.get(tri[2]),
                    ) {
                        if let Some(t) = Triangle::new(a, b, c) {
                            out.push(t);
                        }
                    }
                }
            }
            5 => {
                // TRIANGLE_STRIP
                for i in 0..indices.len().saturating_sub(2) {
                    if out.len() >= MAX_TRIANGLES {
                        break;
                    }
                    let (i0, i1, i2) = if i % 2 == 0 {
                        (indices[i], indices[i + 1], indices[i + 2])
                    } else {
                        (indices[i + 1], indices[i], indices[i + 2])
                    };
                    if let (Some(&a), Some(&b), Some(&c)) =
                        (positions.get(i0), positions.get(i1), positions.get(i2))
                    {
                        if let Some(t) = Triangle::new(a, b, c) {
                            out.push(t);
                        }
                    }
                }
            }
            6 => {
                // TRIANGLE_FAN
                for i in 1..indices.len().saturating_sub(1) {
                    if out.len() >= MAX_TRIANGLES {
                        break;
                    }
                    if let (Some(&a), Some(&b), Some(&c)) = (
                        positions.get(indices[0]),
                        positions.get(indices[i]),
                        positions.get(indices[i + 1]),
                    ) {
                        if let Some(t) = Triangle::new(a, b, c) {
                            out.push(t);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

fn accessor_slice<'a>(
    acc_idx: usize,
    accessors: &[Value],
    buffer_views: &[Value],
    buffers: &'a [Vec<u8>],
    elem_size: usize,
) -> Option<(&'a [u8], usize, usize, u64)> {
    let acc = accessors.get(acc_idx)?;
    let bv_idx = acc.get("bufferView")?.as_u64()? as usize;
    let count = acc.get("count")?.as_u64()? as usize;
    let comp_ty = acc.get("componentType")?.as_u64()?;
    let acc_off = acc.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;

    let bv = buffer_views.get(bv_idx)?;
    let buf_idx = bv.get("buffer")?.as_u64()? as usize;
    let bv_off = bv.get("byteOffset").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
    let stride = bv
        .get("byteStride")
        .and_then(|v| v.as_u64())
        .map(|s| s as usize)
        .unwrap_or(elem_size)
        .max(elem_size);

    let buf = buffers.get(buf_idx)?;
    let start = bv_off.checked_add(acc_off)?;
    if start >= buf.len() {
        return None;
    }
    Some((&buf[start..], count.min(MAX_TRIANGLES * 3), stride, comp_ty))
}

fn read_vec3_accessor(
    acc_idx: usize,
    accessors: &[Value],
    buffer_views: &[Value],
    buffers: &[Vec<u8>],
) -> Option<Vec<Vec3>> {
    let (slice, count, stride, comp_ty) =
        accessor_slice(acc_idx, accessors, buffer_views, buffers, 12)?;
    if comp_ty != 5126 {
        return None; // FLOAT
    }
    let mut out = Vec::with_capacity(count.min(65536));
    for i in 0..count {
        let off = i.checked_mul(stride)?;
        let b = slice.get(off..off + 12)?;
        out.push(Vec3::new(
            f32::from_le_bytes([b[0], b[1], b[2], b[3]]),
            f32::from_le_bytes([b[4], b[5], b[6], b[7]]),
            f32::from_le_bytes([b[8], b[9], b[10], b[11]]),
        ));
    }
    Some(out)
}

fn read_index_accessor(
    acc_idx: usize,
    accessors: &[Value],
    buffer_views: &[Value],
    buffers: &[Vec<u8>],
) -> Option<Vec<usize>> {
    let acc = accessors.get(acc_idx)?;
    let comp_ty = acc.get("componentType")?.as_u64()?;
    let elem_sz = match comp_ty {
        5121 => 1, // UNSIGNED_BYTE
        5123 => 2, // UNSIGNED_SHORT
        5125 => 4, // UNSIGNED_INT
        _ => return None,
    };
    let (slice, count, stride, _) =
        accessor_slice(acc_idx, accessors, buffer_views, buffers, elem_sz)?;
    let mut out = Vec::with_capacity(count.min(65536));
    for i in 0..count {
        let off = i.checked_mul(stride)?;
        let idx = match comp_ty {
            5121 => *slice.get(off)? as usize,
            5123 => {
                let b = slice.get(off..off + 2)?;
                u16::from_le_bytes([b[0], b[1]]) as usize
            }
            5125 => {
                let b = slice.get(off..off + 4)?;
                u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize
            }
            _ => return None,
        };
        out.push(idx);
    }
    Some(out)
}
