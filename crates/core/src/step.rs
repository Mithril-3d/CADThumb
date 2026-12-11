use std::collections::{HashMap, HashSet};
use std::f32::consts::{PI, TAU};

use crate::mesh::{
    LineSegment, Mat4, MeshData, Triangle, UpAxis, Vec3, MAX_SEGMENTS, MAX_TRIANGLES,
};

const MAX_ENTITIES: usize = 500_000;

struct Entity<'a> {
    ty: String,
    body: &'a str,
}

#[derive(Clone, Copy)]
struct Placement {
    origin: Vec3,
    x: Vec3,
    y: Vec3,
    z: Vec3,
}

impl Placement {
    fn to_mat4(self) -> Mat4 {
        Mat4::from_basis_origin(self.x, self.y, self.z, self.origin)
    }
}

pub fn parse_step(data: &[u8]) -> Result<MeshData, String> {
    let text = String::from_utf8_lossy(data);
    if !text
        .get(..text.len().min(4096))
        .unwrap_or(&text)
        .to_ascii_uppercase()
        .contains("ISO-10303-21")
    {
        return Err("File is not an ISO-10303-21 STEP file.".to_string());
    }

    let entities = parse_entities(&text)?;
    let points = parse_vectors(&entities, "CARTESIAN_POINT");
    let directions = parse_vectors(&entities, "DIRECTION");
    let vertices = parse_vertex_points(&entities, &points);
    let placements = parse_placements(&entities, &points, &directions);

    // 1. AP242 ready-made tessellation
    let mut triangles = read_ap242_tessellation(&entities);
    read_poly_loops(&entities, &points, &mut triangles);

    // 2. B-Rep ADVANCED_FACE tessellation (with assembly transforms)
    if triangles.is_empty() {
        tessellate_brep(&entities, &points, &vertices, &placements, &mut triangles);
    }

    // 3. Fallback to wireframe edge graph ONLY if no solid faces were extracted
    let segments = if triangles.is_empty() {
        read_edge_wireframe(&entities, &points, &vertices, &placements)
    } else {
        Vec::new()
    };

    MeshData::new(triangles, segments, UpAxis::ZUp)
}

fn is_interesting(ty: &str) -> bool {
    matches!(
        ty,
        "CARTESIAN_POINT"
            | "DIRECTION"
            | "AXIS2_PLACEMENT_3D"
            | "VERTEX_POINT"
            | "EDGE_CURVE"
            | "ORIENTED_EDGE"
            | "EDGE_LOOP"
            | "FACE_OUTER_BOUND"
            | "FACE_BOUND"
            | "ADVANCED_FACE"
            | "PLANE"
            | "CYLINDRICAL_SURFACE"
            | "CONICAL_SURFACE"
            | "SPHERICAL_SURFACE"
            | "TOROIDAL_SURFACE"
            | "B_SPLINE_SURFACE_WITH_KNOTS"
            | "RATIONAL_B_SPLINE_SURFACE"
            | "LINE"
            | "CIRCLE"
            | "ELLIPSE"
            | "POLYLINE"
            | "SURFACE_CURVE"
            | "TRIMMED_CURVE"
            | "B_SPLINE_CURVE_WITH_KNOTS"
            | "RATIONAL_B_SPLINE_CURVE"
            | "COORDINATES_LIST"
            | "TRIANGULATED_FACE"
            | "TRIANGULATED_SURFACE_SET"
            | "POLY_LOOP"
            | "CLOSED_SHELL"
            | "OPEN_SHELL"
            | "MANIFOLD_SOLID_BREP"
            | "SHELL_BASED_SURFACE_MODEL"
            | "GEOMETRIC_SET"
            | "ADVANCED_BREP_SHAPE_REPRESENTATION"
            | "MANIFOLD_SURFACE_SHAPE_REPRESENTATION"
            | "SHAPE_REPRESENTATION"
            | "MAPPED_ITEM"
            | "REPRESENTATION_MAP"
            | "ITEM_DEFINED_TRANSFORMATION"
            | "REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION"
            | "CONTEXT_DEPENDENT_SHAPE_REPRESENTATION"
            | "COMPLEX"
    )
}

fn parse_entities(text: &str) -> Result<HashMap<u32, Entity<'_>>, String> {
    let bytes = text.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut map = HashMap::new();
    let mut total = 0usize;

    while i < len {
        // Skip /* ... */ comments
        if bytes[i] == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(len);
            continue;
        }
        if bytes[i] != b'#' {
            i += 1;
            continue;
        }
        let id_start = i + 1;
        let mut cursor = id_start;
        while cursor < len && bytes[cursor].is_ascii_digit() {
            cursor += 1;
        }
        if cursor == id_start {
            i += 1;
            continue;
        }
        let Ok(id) = text[id_start..cursor].parse::<u32>() else {
            i = cursor;
            continue;
        };
        skip_ws(bytes, &mut cursor);
        if cursor >= len || bytes[cursor] != b'=' {
            i = cursor;
            continue;
        }
        cursor += 1;
        skip_ws(bytes, &mut cursor);
        if cursor >= len {
            break;
        }

        // Complex entity: #id = ( TYPE1(...) TYPE2(...) );
        if bytes[cursor] == b'(' {
            let body_start = cursor + 1;
            let Some(end) = find_matching_paren(bytes, cursor) else {
                break;
            };
            total += 1;
            if total > MAX_ENTITIES {
                break;
            }
            let inner = &text[body_start..end];
            if let Some((ty, body)) = extract_useful_complex(inner) {
                map.insert(id, Entity { ty, body });
            }
            i = end + 1;
            continue;
        }

        let ty_start = cursor;
        while cursor < len && (bytes[cursor].is_ascii_alphanumeric() || bytes[cursor] == b'_') {
            cursor += 1;
        }
        if cursor == ty_start {
            i = cursor + 1;
            continue;
        }
        let ty = text[ty_start..cursor].to_ascii_uppercase();
        skip_ws(bytes, &mut cursor);
        if cursor >= len || bytes[cursor] != b'(' {
            i = cursor;
            continue;
        }
        let body_start = cursor + 1;
        let Some(end) = find_matching_paren(bytes, cursor) else {
            break;
        };
        total += 1;
        if total > MAX_ENTITIES {
            break;
        }
        if is_interesting(&ty) {
            map.insert(
                id,
                Entity {
                    ty,
                    body: &text[body_start..end],
                },
            );
        }
        i = end + 1;
    }

    Ok(map)
}

/// Extracts the most useful sub-entity from a STEP complex entity instance
/// (e.g. rational B-spline curves/surfaces or representation relationships).
fn extract_useful_complex(inner: &str) -> Option<(String, &str)> {
    let bytes = inner.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut best: Option<(String, &str)> = None;
    let mut is_bspline_curve = false;
    let mut is_bspline_surf = false;

    while i < len {
        skip_ws(bytes, &mut i);
        let start = i;
        while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
            i += 1;
        }
        if i == start {
            i += 1;
            continue;
        }
        let name = inner[start..i].to_ascii_uppercase();
        skip_ws(bytes, &mut i);
        if i >= len || bytes[i] != b'(' {
            continue;
        }
        let body_start = i + 1;
        let end = find_matching_paren(bytes, i)?;
        let body = &inner[body_start..end];
        match name.as_str() {
            "B_SPLINE_CURVE" => {
                is_bspline_curve = true;
                best = Some(("COMPLEX_BSPLINE_CURVE".to_string(), inner));
            }
            "B_SPLINE_SURFACE" => {
                is_bspline_surf = true;
                best = Some(("COMPLEX_BSPLINE_SURFACE".to_string(), inner));
            }
            "REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION" => {
                return Some(("COMPLEX_REP_REL".to_string(), inner));
            }
            _ => {
                if !is_bspline_curve && !is_bspline_surf && is_interesting(&name) {
                    best = Some((name, body));
                }
            }
        }
        i = end + 1;
    }
    best
}

fn find_matching_paren(bytes: &[u8], open_pos: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut quoted = false;
    let mut i = open_pos;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\'' {
            if quoted && i + 1 < bytes.len() && bytes[i + 1] == b'\'' {
                i += 2;
                continue;
            }
            quoted = !quoted;
        } else if !quoted {
            if b == b'(' {
                depth += 1;
            } else if b == b')' {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
        }
        i += 1;
    }
    None
}

#[inline]
fn skip_ws(bytes: &[u8], i: &mut usize) {
    while *i < bytes.len() && bytes[*i].is_ascii_whitespace() {
        *i += 1;
    }
}

fn split_args(body: &str) -> Vec<&str> {
    let bytes = body.as_bytes();
    let mut out = Vec::new();
    let mut start = 0usize;
    let mut depth = 0usize;
    let mut quoted = false;
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\'' {
            if quoted && i + 1 < bytes.len() && bytes[i + 1] == b'\'' {
                i += 2;
                continue;
            }
            quoted = !quoted;
        } else if !quoted {
            if b == b'(' {
                depth += 1;
            } else if b == b')' {
                depth = depth.saturating_sub(1);
            } else if b == b',' && depth == 0 {
                out.push(body[start..i].trim());
                start = i + 1;
            }
        }
        i += 1;
    }
    out.push(body[start..].trim());
    out
}

fn parse_ref(s: &str) -> Option<u32> {
    let pos = s.find('#')?;
    let rest = &s[pos + 1..];
    let end = rest
        .bytes()
        .position(|b| !b.is_ascii_digit())
        .unwrap_or(rest.len());
    rest[..end].parse::<u32>().ok()
}

fn parse_refs(s: &str) -> Vec<u32> {
    let bytes = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'#' {
            let start = i + 1;
            let mut end = start;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
            if end > start {
                if let Ok(id) = s[start..end].parse::<u32>() {
                    out.push(id);
                }
            }
            i = end;
        } else {
            i += 1;
        }
    }
    out
}

fn parse_f32s(s: &str) -> Vec<f32> {
    let mut out = Vec::new();
    for tok in s.split(|c: char| c == '(' || c == ')' || c == ',' || c.is_ascii_whitespace()) {
        if !tok.is_empty() {
            if let Ok(v) = tok.parse::<f32>() {
                if v.is_finite() {
                    out.push(v);
                }
            }
        }
    }
    out
}

fn parse_usizes(s: &str) -> Vec<usize> {
    let mut out = Vec::new();
    for tok in s.split(|c: char| c == '(' || c == ')' || c == ',' || c.is_ascii_whitespace()) {
        if !tok.is_empty() {
            if let Ok(v) = tok.parse::<usize>() {
                out.push(v);
            }
        }
    }
    out
}

fn parse_vectors(entities: &HashMap<u32, Entity<'_>>, target_ty: &str) -> HashMap<u32, Vec3> {
    let mut out = HashMap::new();
    for (&id, ent) in entities {
        if ent.ty != target_ty {
            continue;
        }
        let args = split_args(ent.body);
        if args.len() < 2 {
            continue;
        }
        let nums = parse_f32s(args[1]);
        if nums.len() >= 3 {
            out.insert(id, Vec3::new(nums[0], nums[1], nums[2]));
        }
    }
    out
}

fn parse_vertex_points(
    entities: &HashMap<u32, Entity<'_>>,
    points: &HashMap<u32, Vec3>,
) -> HashMap<u32, Vec3> {
    let mut out = HashMap::new();
    for (&id, ent) in entities {
        if ent.ty != "VERTEX_POINT" {
            continue;
        }
        let args = split_args(ent.body);
        if let Some(pid) = args.get(1).and_then(|s| parse_ref(s)) {
            if let Some(&p) = points.get(&pid) {
                out.insert(id, p);
            }
        }
    }
    out
}

fn parse_placements(
    entities: &HashMap<u32, Entity<'_>>,
    points: &HashMap<u32, Vec3>,
    directions: &HashMap<u32, Vec3>,
) -> HashMap<u32, Placement> {
    let mut out = HashMap::new();
    for (&id, ent) in entities {
        if ent.ty != "AXIS2_PLACEMENT_3D" {
            continue;
        }
        let args = split_args(ent.body);
        let Some(origin) = args
            .get(1)
            .and_then(|s| parse_ref(s))
            .and_then(|pid| points.get(&pid))
            .copied()
        else {
            continue;
        };
        let z = args
            .get(2)
            .and_then(|s| parse_ref(s))
            .and_then(|did| directions.get(&did))
            .copied()
            .unwrap_or(Vec3::Z)
            .normalize_or(Vec3::Z);
        let raw_x = args
            .get(3)
            .and_then(|s| parse_ref(s))
            .and_then(|did| directions.get(&did))
            .copied()
            .unwrap_or_else(|| if z.x.abs() < 0.8 { Vec3::X } else { Vec3::Y });
        let x = (raw_x - z * raw_x.dot(z))
            .normalize_or(if z.x.abs() < 0.8 { Vec3::X } else { Vec3::Y });
        let y = z.cross(x).normalize_or(Vec3::Y);
        out.insert(id, Placement { origin, x, y, z });
    }
    out
}

// ============================================================================
// 1. AP242 Tessellation & Poly Loops
// ============================================================================

fn read_ap242_tessellation(entities: &HashMap<u32, Entity<'_>>) -> Vec<Triangle> {
    let mut coord_lists: HashMap<u32, Vec<Vec3>> = HashMap::new();
    for (&id, ent) in entities {
        if ent.ty != "COORDINATES_LIST" {
            continue;
        }
        let args = split_args(ent.body);
        if args.len() < 3 {
            continue;
        }
        let nums = parse_f32s(args[2]);
        let mut pts = Vec::with_capacity(nums.len() / 3);
        for chunk in nums.chunks_exact(3) {
            pts.push(Vec3::new(chunk[0], chunk[1], chunk[2]));
        }
        if !pts.is_empty() {
            coord_lists.insert(id, pts);
        }
    }

    let mut out = Vec::new();
    for ent in entities.values() {
        if ent.ty != "TRIANGULATED_FACE" && ent.ty != "TRIANGULATED_SURFACE_SET" {
            continue;
        }
        let args = split_args(ent.body);
        if args.len() < 6 {
            continue;
        }
        let Some(cid) = parse_ref(args[1]) else {
            continue;
        };
        let Some(coords) = coord_lists.get(&cid) else {
            continue;
        };
        let pnindex = parse_usizes(args[args.len() - 2]);
        let tri_idx = parse_usizes(args[args.len() - 1]);
        for tri in tri_idx.chunks_exact(3) {
            if out.len() >= MAX_TRIANGLES {
                return out;
            }
            let map_idx = |i: usize| -> Option<usize> {
                if i == 0 {
                    return None;
                }
                let mapped = if pnindex.is_empty() {
                    i
                } else {
                    *pnindex.get(i - 1)?
                };
                mapped.checked_sub(1)
            };
            let (Some(a), Some(b), Some(c)) = (map_idx(tri[0]), map_idx(tri[1]), map_idx(tri[2]))
            else {
                continue;
            };
            if let (Some(&va), Some(&vb), Some(&vc)) = (coords.get(a), coords.get(b), coords.get(c))
            {
                if let Some(t) = Triangle::new(va, vb, vc) {
                    out.push(t);
                }
            }
        }
    }
    out
}

fn read_poly_loops(
    entities: &HashMap<u32, Entity<'_>>,
    points: &HashMap<u32, Vec3>,
    out: &mut Vec<Triangle>,
) {
    for ent in entities.values() {
        if ent.ty != "POLY_LOOP" {
            continue;
        }
        let args = split_args(ent.body);
        if args.len() < 2 {
            continue;
        }
        let mut pts: Vec<Vec3> = parse_refs(args[1])
            .into_iter()
            .filter_map(|id| points.get(&id).copied())
            .collect();
        if pts.len() > 2 && (pts[0] - *pts.last().unwrap()).length_sq() < 1e-10 {
            pts.pop();
        }
        for i in 1..pts.len().saturating_sub(1) {
            if out.len() >= MAX_TRIANGLES {
                return;
            }
            if let Some(t) = Triangle::new(pts[0], pts[i], pts[i + 1]) {
                out.push(t);
            }
        }
    }
}

// ============================================================================
// 2. Assembly Transforms & B-Rep ADVANCED_FACE Tessellation
// ============================================================================

fn collect_face_transforms(
    entities: &HashMap<u32, Entity<'_>>,
    placements: &HashMap<u32, Placement>,
) -> Vec<(u32, Mat4)> {
    // Map: representation id -> Vec<(child_rep_id, transform)>
    let mut rep_children: HashMap<u32, Vec<(u32, Mat4)>> = HashMap::new();
    let mut has_parent: HashSet<u32> = HashSet::new();

    // ITEM_DEFINED_TRANSFORMATION(#from, #to) -> Mat4
    let mut transforms: HashMap<u32, Mat4> = HashMap::new();
    for (&id, ent) in entities {
        if ent.ty == "ITEM_DEFINED_TRANSFORMATION" {
            let args = split_args(ent.body);
            let from = args
                .get(2)
                .and_then(|s| parse_ref(s))
                .and_then(|pid| placements.get(&pid))
                .copied();
            let to = args
                .get(3)
                .and_then(|s| parse_ref(s))
                .and_then(|pid| placements.get(&pid))
                .copied();
            if let (Some(f), Some(t)) = (from, to) {
                transforms.insert(id, t.to_mat4().mul_mat(f.to_mat4().inverse_rigid()));
            }
        }
    }

    // REPRESENTATION_MAP(#origin_axis, #mapped_rep)
    let mut rep_maps: HashMap<u32, (Mat4, u32)> = HashMap::new();
    for (&id, ent) in entities {
        if ent.ty == "REPRESENTATION_MAP" {
            let args = split_args(ent.body);
            let origin_mat = args
                .get(0)
                .and_then(|s| parse_ref(s))
                .and_then(|pid| placements.get(&pid))
                .map(|p| p.to_mat4().inverse_rigid())
                .unwrap_or(Mat4::IDENTITY);
            if let Some(rep_id) = args.get(1).and_then(|s| parse_ref(s)) {
                rep_maps.insert(id, (origin_mat, rep_id));
            }
        }
    }

    // Complex REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION
    for ent in entities.values() {
        if ent.ty == "COMPLEX_REP_REL" {
            if let Some((rep1, rep2, xform_id)) = parse_complex_rep_rel(ent.body) {
                if let Some(&mat) = transforms.get(&xform_id) {
                    // rep2 is parent assembly, rep1 is child component (ISO 10303-43)
                    rep_children.entry(rep2).or_default().push((rep1, mat));
                    has_parent.insert(rep1);
                }
            }
        }
    }

    // Shape representations & MAPPED_ITEM
    let mut rep_items: HashMap<u32, Vec<u32>> = HashMap::new();
    for (&id, ent) in entities {
        if matches!(
            ent.ty.as_str(),
            "SHAPE_REPRESENTATION"
                | "ADVANCED_BREP_SHAPE_REPRESENTATION"
                | "MANIFOLD_SURFACE_SHAPE_REPRESENTATION"
        ) {
            let args = split_args(ent.body);
            if let Some(items_str) = args.get(1) {
                let items = parse_refs(items_str);
                for &item_id in &items {
                    if let Some(item_ent) = entities.get(&item_id) {
                        if item_ent.ty == "MAPPED_ITEM" {
                            let margs = split_args(item_ent.body);
                            let map_id = margs.get(1).and_then(|s| parse_ref(s));
                            let target_axis = margs
                                .get(2)
                                .and_then(|s| parse_ref(s))
                                .and_then(|pid| placements.get(&pid))
                                .map(|p| p.to_mat4())
                                .unwrap_or(Mat4::IDENTITY);
                            if let Some((inv_origin, child_rep)) =
                                map_id.and_then(|mid| rep_maps.get(&mid)).copied()
                            {
                                let mat = target_axis.mul_mat(inv_origin);
                                rep_children.entry(id).or_default().push((child_rep, mat));
                                has_parent.insert(child_rep);
                            }
                        }
                    }
                }
                rep_items.insert(id, items);
            }
        }
    }

    // If there are assembly relationships, traverse from root representations
    let mut face_instances: Vec<(u32, Mat4)> = Vec::new();
    if !rep_children.is_empty() {
        let roots: Vec<u32> = rep_items
            .keys()
            .copied()
            .filter(|id| !has_parent.contains(id))
            .collect();
        for root in roots {
            traverse_rep(
                root,
                Mat4::IDENTITY,
                0,
                entities,
                &rep_items,
                &rep_children,
                &mut face_instances,
            );
        }
    }

    if !face_instances.is_empty() {
        return face_instances;
    }

    // Fallback: all ADVANCED_FACE with identity transform
    entities
        .iter()
        .filter(|(_, e)| e.ty == "ADVANCED_FACE")
        .map(|(&id, _)| (id, Mat4::IDENTITY))
        .collect()
}

fn parse_complex_rep_rel(inner: &str) -> Option<(u32, u32, u32)> {
    let bytes = inner.as_bytes();
    let mut i = 0;
    let mut rep1 = None;
    let mut rep2 = None;
    let mut xform = None;
    while i < bytes.len() {
        skip_ws(bytes, &mut i);
        let start = i;
        while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
            i += 1;
        }
        if i == start {
            i += 1;
            continue;
        }
        let name = inner[start..i].to_ascii_uppercase();
        skip_ws(bytes, &mut i);
        if i >= bytes.len() || bytes[i] != b'(' {
            continue;
        }
        let body_start = i + 1;
        let end = find_matching_paren(bytes, i)?;
        let body = &inner[body_start..end];
        if name == "REPRESENTATION_RELATIONSHIP" {
            let args = split_args(body);
            rep1 = args.get(2).and_then(|s| parse_ref(s));
            rep2 = args.get(3).and_then(|s| parse_ref(s));
        } else if name == "REPRESENTATION_RELATIONSHIP_WITH_TRANSFORMATION" {
            xform = parse_ref(body);
        }
        i = end + 1;
    }
    Some((rep1?, rep2?, xform?))
}

fn traverse_rep(
    rep_id: u32,
    mat: Mat4,
    depth: usize,
    entities: &HashMap<u32, Entity<'_>>,
    rep_items: &HashMap<u32, Vec<u32>>,
    rep_children: &HashMap<u32, Vec<(u32, Mat4)>>,
    out: &mut Vec<(u32, Mat4)>,
) {
    if depth > 16 || out.len() > 200_000 {
        return;
    }
    if let Some(items) = rep_items.get(&rep_id) {
        for &item_id in items {
            collect_faces_from_item(item_id, mat, 0, entities, out);
        }
    }
    if let Some(children) = rep_children.get(&rep_id) {
        for &(child_id, child_mat) in children {
            traverse_rep(
                child_id,
                mat.mul_mat(child_mat),
                depth + 1,
                entities,
                rep_items,
                rep_children,
                out,
            );
        }
    }
}

fn collect_faces_from_item(
    id: u32,
    mat: Mat4,
    depth: usize,
    entities: &HashMap<u32, Entity<'_>>,
    out: &mut Vec<(u32, Mat4)>,
) {
    if depth > 8 || out.len() > 200_000 {
        return;
    }
    let Some(ent) = entities.get(&id) else {
        return;
    };
    match ent.ty.as_str() {
        "ADVANCED_FACE" => out.push((id, mat)),
        "CLOSED_SHELL" | "OPEN_SHELL" | "SHELL_BASED_SURFACE_MODEL" | "GEOMETRIC_SET" => {
            let args = split_args(ent.body);
            if let Some(list) = args.get(1) {
                for child in parse_refs(list) {
                    collect_faces_from_item(child, mat, depth + 1, entities, out);
                }
            }
        }
        "MANIFOLD_SOLID_BREP" => {
            let args = split_args(ent.body);
            if let Some(shell) = args.get(1).and_then(|s| parse_ref(s)) {
                collect_faces_from_item(shell, mat, depth + 1, entities, out);
            }
        }
        _ => {}
    }
}

fn tessellate_brep(
    entities: &HashMap<u32, Entity<'_>>,
    points: &HashMap<u32, Vec3>,
    vertices: &HashMap<u32, Vec3>,
    placements: &HashMap<u32, Placement>,
    out: &mut Vec<Triangle>,
) {
    let face_instances = collect_face_transforms(entities, placements);
    for (face_id, xform) in face_instances {
        if out.len() >= MAX_TRIANGLES {
            break;
        }
        let Some(face_ent) = entities.get(&face_id) else {
            continue;
        };
        let args = split_args(face_ent.body);
        if args.len() < 4 {
            continue;
        }
        let bound_ids = parse_refs(args[1]);
        let Some(surf_id) = parse_ref(args[2]) else {
            continue;
        };
        let Some(surf_ent) = entities.get(&surf_id) else {
            continue;
        };

        // Extract outer loop and inner (hole) loops
        let mut outer_loop: Option<Vec<Vec3>> = None;
        let mut inner_loops: Vec<Vec<Vec3>> = Vec::new();
        for bid in bound_ids {
            let Some(bent) = entities.get(&bid) else {
                continue;
            };
            let bargs = split_args(bent.body);
            if bargs.len() < 3 {
                continue;
            }
            let Some(loop_id) = parse_ref(bargs[1]) else {
                continue;
            };
            let bound_sense = !bargs[2].contains(".F.");
            let Some(pts) = extract_edge_loop(loop_id, bound_sense, entities, points, vertices, placements)
            else {
                continue;
            };
            if pts.len() < 3 {
                continue;
            }
            if bent.ty == "FACE_OUTER_BOUND" && outer_loop.is_none() {
                outer_loop = Some(pts);
            } else {
                inner_loops.push(pts);
            }
        }

        let mut local_tris = Vec::new();
        match surf_ent.ty.as_str() {
            "PLANE" => {
                if let Some(outer) = outer_loop.or_else(|| inner_loops.pop()) {
                    tessellate_planar_face(surf_ent.body, &outer, &inner_loops, placements, &mut local_tris);
                }
            }
            "CYLINDRICAL_SURFACE" => {
                let mut all_loops = Vec::new();
                if let Some(o) = outer_loop {
                    all_loops.push(o);
                }
                all_loops.extend(inner_loops);
                tessellate_cylindrical_face(surf_ent.body, &all_loops, placements, &mut local_tris);
            }
            "CONICAL_SURFACE" => {
                let mut all_loops = Vec::new();
                if let Some(o) = outer_loop {
                    all_loops.push(o);
                }
                all_loops.extend(inner_loops);
                tessellate_conical_face(surf_ent.body, &all_loops, placements, &mut local_tris);
            }
            "SPHERICAL_SURFACE" => {
                let mut all_loops = Vec::new();
                if let Some(o) = outer_loop {
                    all_loops.push(o);
                }
                all_loops.extend(inner_loops);
                tessellate_spherical_face(surf_ent.body, &all_loops, placements, &mut local_tris);
            }
            "TOROIDAL_SURFACE" => {
                let mut all_loops = Vec::new();
                if let Some(o) = outer_loop {
                    all_loops.push(o);
                }
                all_loops.extend(inner_loops);
                tessellate_toroidal_face(surf_ent.body, &all_loops, placements, &mut local_tris);
            }
            "B_SPLINE_SURFACE_WITH_KNOTS" | "COMPLEX_BSPLINE_SURFACE" => {
                tessellate_bspline_surface(surf_ent, points, &mut local_tris);
                if local_tris.is_empty() {
                    if let Some(outer) = outer_loop.or_else(|| inner_loops.pop()) {
                        tessellate_fallback_loop(&outer, &mut local_tris);
                    }
                }
            }
            _ => {
                if let Some(outer) = outer_loop.or_else(|| inner_loops.pop()) {
                    tessellate_fallback_loop(&outer, &mut local_tris);
                }
            }
        }

        for t in local_tris {
            if out.len() >= MAX_TRIANGLES {
                break;
            }
            let a = xform.transform_point(t.a);
            let b = xform.transform_point(t.b);
            let c = xform.transform_point(t.c);
            if let Some(transformed) = Triangle::new(a, b, c) {
                out.push(transformed);
            }
        }
    }
}

fn extract_edge_loop(
    loop_id: u32,
    bound_sense: bool,
    entities: &HashMap<u32, Entity<'_>>,
    points: &HashMap<u32, Vec3>,
    vertices: &HashMap<u32, Vec3>,
    placements: &HashMap<u32, Placement>,
) -> Option<Vec<Vec3>> {
    let lent = entities.get(&loop_id)?;
    if lent.ty != "EDGE_LOOP" {
        return None;
    }
    let largs = split_args(lent.body);
    let oe_ids = parse_refs(largs.get(1)?);
    let mut poly: Vec<Vec3> = Vec::new();

    for oe_id in oe_ids {
        let Some(oe_ent) = entities.get(&oe_id) else {
            continue;
        };
        let oeargs = split_args(oe_ent.body);
        if oeargs.len() < 5 {
            continue;
        }
        let Some(ec_id) = parse_ref(oeargs[3]) else {
            continue;
        };
        let oe_sense = !oeargs[4].contains(".F.");
        let Some(mut edge_pts) = sample_edge_curve(ec_id, entities, points, vertices, placements)
        else {
            continue;
        };
        if !oe_sense {
            edge_pts.reverse();
        }
        for p in edge_pts {
            if let Some(&last) = poly.last() {
                if (p - last).length_sq() < 1e-10 {
                    continue;
                }
            }
            poly.push(p);
        }
    }

    if poly.len() > 2 && (poly[0] - *poly.last().unwrap()).length_sq() < 1e-10 {
        poly.pop();
    }
    if !bound_sense {
        poly.reverse();
    }
    Some(poly)
}

fn sample_edge_curve(
    ec_id: u32,
    entities: &HashMap<u32, Entity<'_>>,
    points: &HashMap<u32, Vec3>,
    vertices: &HashMap<u32, Vec3>,
    placements: &HashMap<u32, Placement>,
) -> Option<Vec<Vec3>> {
    let ent = entities.get(&ec_id)?;
    if ent.ty != "EDGE_CURVE" {
        return None;
    }
    let args = split_args(ent.body);
    if args.len() < 5 {
        return None;
    }
    let start = parse_ref(args[1]).and_then(|id| vertices.get(&id)).copied()?;
    let end = parse_ref(args[2]).and_then(|id| vertices.get(&id)).copied()?;
    let curve_id = parse_ref(args[3])?;
    let same_sense = !args[4].contains(".F.");

    let mut pts = match resolve_curve(curve_id, entities, 0) {
        Some(c) => sample_curve(c, start, end, same_sense, points, placements),
        None => vec![start, end],
    };
    if pts.len() < 2 {
        pts = vec![start, end];
    }
    pts[0] = start;
    *pts.last_mut().unwrap() = end;
    Some(pts)
}

fn resolve_curve<'a>(
    id: u32,
    entities: &'a HashMap<u32, Entity<'a>>,
    depth: usize,
) -> Option<&'a Entity<'a>> {
    if depth > 4 {
        return None;
    }
    let ent = entities.get(&id)?;
    if ent.ty == "SURFACE_CURVE" || ent.ty == "TRIMMED_CURVE" {
        let args = split_args(ent.body);
        if let Some(nested) = args.get(1).and_then(|s| parse_ref(s)) {
            return resolve_curve(nested, entities, depth + 1);
        }
    }
    Some(ent)
}

fn sample_curve(
    curve: &Entity<'_>,
    start: Vec3,
    end: Vec3,
    same_sense: bool,
    points: &HashMap<u32, Vec3>,
    placements: &HashMap<u32, Placement>,
) -> Vec<Vec3> {
    match curve.ty.as_str() {
        "CIRCLE" => {
            let args = split_args(curve.body);
            let pl = args.get(1).and_then(|s| parse_ref(s)).and_then(|id| placements.get(&id)).copied();
            let r = args.get(2).and_then(|s| s.parse::<f32>().ok());
            if let (Some(pl), Some(r)) = (pl, r) {
                return sample_conic(pl, r, r, start, end, same_sense);
            }
        }
        "ELLIPSE" => {
            let args = split_args(curve.body);
            let pl = args.get(1).and_then(|s| parse_ref(s)).and_then(|id| placements.get(&id)).copied();
            let rx = args.get(2).and_then(|s| s.parse::<f32>().ok());
            let ry = args.get(3).and_then(|s| s.parse::<f32>().ok());
            if let (Some(pl), Some(rx), Some(ry)) = (pl, rx, ry) {
                return sample_conic(pl, rx, ry, start, end, same_sense);
            }
        }
        "POLYLINE" => {
            let args = split_args(curve.body);
            if let Some(list) = args.get(1) {
                let pts: Vec<Vec3> = parse_refs(list)
                    .into_iter()
                    .filter_map(|id| points.get(&id).copied())
                    .collect();
                if pts.len() >= 2 {
                    return pts;
                }
            }
        }
        "B_SPLINE_CURVE_WITH_KNOTS" => {
            let args = split_args(curve.body);
            return sample_bspline_curve(&args, None, points, start, end);
        }
        "COMPLEX_BSPLINE_CURVE" => {
            return sample_complex_bspline_curve(curve.body, points, start, end);
        }
        _ => {}
    }
    vec![start, end]
}

fn sample_conic(
    pl: Placement,
    rx: f32,
    ry: f32,
    start: Vec3,
    end: Vec3,
    same_sense: bool,
) -> Vec<Vec3> {
    if !rx.is_finite() || !ry.is_finite() || rx <= 0.0 || ry <= 0.0 {
        return vec![start, end];
    }
    let angle_of = |p: Vec3| -> f32 {
        let d = p - pl.origin;
        (d.dot(pl.y) / ry).atan2(d.dot(pl.x) / rx)
    };
    let a0 = angle_of(start);
    let a1 = angle_of(end);
    let closed = (start - end).length_sq() <= rx.max(ry).powi(2) * 1e-8;
    let mut sweep = if closed {
        if same_sense { TAU } else { -TAU }
    } else {
        let mut s = a1 - a0;
        if same_sense {
            while s <= 0.0 {
                s += TAU;
            }
        } else {
            while s >= 0.0 {
                s -= TAU;
            }
        }
        s
    };
    if sweep.abs() < 1e-5 {
        sweep = if same_sense { TAU } else { -TAU };
    }
    let samples = ((sweep.abs() / TAU) * 28.0).ceil().clamp(4.0, 28.0) as usize;
    let mut out = Vec::with_capacity(samples + 1);
    for i in 0..=samples {
        let ang = a0 + sweep * (i as f32 / samples as f32);
        out.push(pl.origin + pl.x * (ang.cos() * rx) + pl.y * (ang.sin() * ry));
    }
    out
}

fn sample_complex_bspline_curve(
    inner: &str,
    points: &HashMap<u32, Vec3>,
    start: Vec3,
    end: Vec3,
) -> Vec<Vec3> {
    let bytes = inner.as_bytes();
    let mut i = 0;
    let mut degree = 0usize;
    let mut controls = Vec::new();
    let mut mults = Vec::new();
    let mut knots = Vec::new();
    let mut weights: Option<Vec<f32>> = None;

    while i < bytes.len() {
        skip_ws(bytes, &mut i);
        let s = i;
        while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
            i += 1;
        }
        if i == s {
            i += 1;
            continue;
        }
        let name = inner[s..i].to_ascii_uppercase();
        skip_ws(bytes, &mut i);
        if i >= bytes.len() || bytes[i] != b'(' {
            continue;
        }
        let bs = i + 1;
        let Some(be) = find_matching_paren(bytes, i) else {
            break;
        };
        let body = &inner[bs..be];
        let args = split_args(body);
        match name.as_str() {
            "B_SPLINE_CURVE" if args.len() >= 2 => {
                degree = args[0].parse().unwrap_or(0);
                controls = parse_refs(args[1])
                    .into_iter()
                    .filter_map(|id| points.get(&id).copied())
                    .collect();
            }
            "B_SPLINE_CURVE_WITH_KNOTS" if args.len() >= 2 => {
                mults = parse_usizes(args[0]);
                knots = parse_f32s(args[1]);
            }
            "RATIONAL_B_SPLINE_CURVE" if !args.is_empty() => {
                weights = Some(parse_f32s(args[0]));
            }
            _ => {}
        }
        i = be + 1;
    }

    evaluate_bspline_curve(degree, &controls, &mults, &knots, weights.as_deref(), start, end)
}

fn sample_bspline_curve(
    args: &[&str],
    weights: Option<&[f32]>,
    points: &HashMap<u32, Vec3>,
    start: Vec3,
    end: Vec3,
) -> Vec<Vec3> {
    if args.len() < 8 {
        return vec![start, end];
    }
    let degree: usize = args[1].parse().unwrap_or(0);
    let controls: Vec<Vec3> = parse_refs(args[2])
        .into_iter()
        .filter_map(|id| points.get(&id).copied())
        .collect();
    let mults = parse_usizes(args[6]);
    let distinct = parse_f32s(args[7]);
    evaluate_bspline_curve(degree, &controls, &mults, &distinct, weights, start, end)
}

fn evaluate_bspline_curve(
    degree: usize,
    controls: &[Vec3],
    mults: &[usize],
    distinct: &[f32],
    weights: Option<&[f32]>,
    start: Vec3,
    end: Vec3,
) -> Vec<Vec3> {
    if degree < 1
        || degree > 8
        || controls.len() <= degree
        || mults.len() != distinct.len()
    {
        return if controls.len() >= 2 {
            controls.to_vec()
        } else {
            vec![start, end]
        };
    }
    let mut knots = Vec::new();
    let expected = controls.len() + degree + 1;
    for (&m, &k) in mults.iter().zip(distinct.iter()) {
        for _ in 0..m {
            if knots.len() > expected {
                break;
            }
            knots.push(k);
        }
    }
    if knots.len() != expected {
        return controls.to_vec();
    }
    let t0 = knots[degree];
    let t1 = knots[controls.len()];
    if !t0.is_finite() || !t1.is_finite() || t1 <= t0 {
        return controls.to_vec();
    }
    let samples = (controls.len() * 3).clamp(8, 36);
    let mut out = Vec::with_capacity(samples + 1);
    for i in 0..=samples {
        let t = t0 + (t1 - t0) * (i as f32 / samples as f32);
        out.push(de_boor_rational(controls, weights, &knots, degree, t));
    }
    out
}

fn de_boor_rational(
    controls: &[Vec3],
    weights: Option<&[f32]>,
    knots: &[f32],
    degree: usize,
    t: f32,
) -> Vec3 {
    let n = controls.len() - 1;
    let mut span = n;
    if t < knots[n + 1] {
        for idx in degree..=n {
            if t >= knots[idx] && t < knots[idx + 1] {
                span = idx;
                break;
            }
        }
    }
    let mut d = vec![(Vec3::ZERO, 1.0f32); degree + 1];
    for j in 0..=degree {
        let ci = span - degree + j;
        let w = weights.and_then(|ws| ws.get(ci).copied()).unwrap_or(1.0).max(1e-6);
        d[j] = (controls[ci] * w, w);
    }
    for r in 1..=degree {
        for j in (r..=degree).rev() {
            let ki = span - degree + j;
            let denom = knots[ki + degree - r + 1] - knots[ki];
            let alpha = if denom.abs() < 1e-12 {
                0.0
            } else {
                ((t - knots[ki]) / denom).clamp(0.0, 1.0)
            };
            let (p0, w0) = d[j - 1];
            let (p1, w1) = d[j];
            d[j] = (p0.lerp(p1, alpha), w0 + (w1 - w0) * alpha);
        }
    }
    let (p, w) = d[degree];
    if w.abs() > 1e-12 {
        p * (1.0 / w)
    } else {
        p
    }
}

// ============================================================================
// 3. Surface Tessellators (Plane, Cylinder, Cone, Sphere, Torus, B-Spline)
// ============================================================================

fn tessellate_planar_face(
    surf_body: &str,
    outer: &[Vec3],
    holes: &[Vec<Vec3>],
    placements: &HashMap<u32, Placement>,
    out: &mut Vec<Triangle>,
) {
    let args = split_args(surf_body);
    let (origin, ax, ay) = if let Some(pl) = args
        .get(1)
        .and_then(|s| parse_ref(s))
        .and_then(|id| placements.get(&id))
        .copied()
    {
        (pl.origin, pl.x, pl.y)
    } else {
        let Some((o, x, y)) = fit_plane_basis(outer) else {
            return;
        };
        (o, x, y)
    };

    let project = |pts: &[Vec3]| -> Vec<[f32; 2]> {
        pts.iter()
            .map(|&p| {
                let d = p - origin;
                [d.dot(ax), d.dot(ay)]
            })
            .collect()
    };

    let mut outer_3d = outer.to_vec();
    let mut outer_2d = project(&outer_3d);
    if polygon_signed_area(&outer_2d) < 0.0 {
        outer_3d.reverse();
        outer_2d.reverse();
    }

    // Merge holes via simple rightmost-vertex bridge into outer polygon
    let mut hole_list: Vec<(Vec<Vec3>, Vec<[f32; 2]>)> = holes
        .iter()
        .filter(|h| h.len() >= 3)
        .map(|h| {
            let mut h3 = h.clone();
            let mut h2 = project(&h3);
            if polygon_signed_area(&h2) > 0.0 {
                h3.reverse();
                h2.reverse();
            }
            (h3, h2)
        })
        .collect();

    // Sort holes by rightmost X descending so bridges don't cross unprocessed holes
    hole_list.sort_by(|a, b| {
        let max_a = a.1.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max);
        let max_b = b.1.iter().map(|p| p[0]).fold(f32::NEG_INFINITY, f32::max);
        max_b.partial_cmp(&max_a).unwrap_or(std::cmp::Ordering::Equal)
    });

    for (h3, h2) in hole_list {
        merge_hole(&mut outer_3d, &mut outer_2d, &h3, &h2);
    }

    ear_clip_3d(&outer_3d, &outer_2d, out);
}

fn tessellate_cylindrical_face(
    surf_body: &str,
    loops: &[Vec<Vec3>],
    placements: &HashMap<u32, Placement>,
    out: &mut Vec<Triangle>,
) {
    let args = split_args(surf_body);
    let Some(pl) = args.get(1).and_then(|s| parse_ref(s)).and_then(|id| placements.get(&id)).copied() else {
        return;
    };
    let Some(radius) = args.get(2).and_then(|s| s.parse::<f32>().ok()) else {
        return;
    };
    if !radius.is_finite() || radius <= 0.0 {
        return;
    }

    let (z_min, z_max, a_start, a_sweep) = compute_axial_angular_bounds(pl, loops);
    if (z_max - z_min) < 1e-6 || a_sweep.abs() < 1e-4 {
        return;
    }

    let u_steps = ((a_sweep.abs() / TAU) * 28.0).ceil().clamp(4.0, 28.0) as usize;
    let v_steps = 2usize;

    for iu in 0..u_steps {
        let a0 = a_start + a_sweep * (iu as f32 / u_steps as f32);
        let a1 = a_start + a_sweep * ((iu + 1) as f32 / u_steps as f32);
        let r0 = pl.x * (a0.cos() * radius) + pl.y * (a0.sin() * radius);
        let r1 = pl.x * (a1.cos() * radius) + pl.y * (a1.sin() * radius);
        for iv in 0..v_steps {
            let z0 = z_min + (z_max - z_min) * (iv as f32 / v_steps as f32);
            let z1 = z_min + (z_max - z_min) * ((iv + 1) as f32 / v_steps as f32);
            let p00 = pl.origin + r0 + pl.z * z0;
            let p10 = pl.origin + r1 + pl.z * z0;
            let p11 = pl.origin + r1 + pl.z * z1;
            let p01 = pl.origin + r0 + pl.z * z1;
            if let Some(t) = Triangle::new(p00, p10, p11) {
                out.push(t);
            }
            if let Some(t) = Triangle::new(p00, p11, p01) {
                out.push(t);
            }
        }
    }
}

fn tessellate_conical_face(
    surf_body: &str,
    loops: &[Vec<Vec3>],
    placements: &HashMap<u32, Placement>,
    out: &mut Vec<Triangle>,
) {
    let args = split_args(surf_body);
    let Some(pl) = args.get(1).and_then(|s| parse_ref(s)).and_then(|id| placements.get(&id)).copied() else {
        return;
    };
    let Some(base_r) = args.get(2).and_then(|s| s.parse::<f32>().ok()) else {
        return;
    };
    let Some(semi_angle) = args.get(3).and_then(|s| s.parse::<f32>().ok()) else {
        return;
    };
    if !base_r.is_finite() || !semi_angle.is_finite() {
        return;
    }

    let (z_min, z_max, a_start, a_sweep) = compute_axial_angular_bounds(pl, loops);
    if (z_max - z_min) < 1e-6 || a_sweep.abs() < 1e-4 {
        return;
    }
    let tan_a = semi_angle.tan();
    let u_steps = ((a_sweep.abs() / TAU) * 28.0).ceil().clamp(4.0, 28.0) as usize;
    let eval = |ang: f32, z: f32| -> Vec3 {
        let r = (base_r + z * tan_a).max(0.0);
        pl.origin + pl.x * (ang.cos() * r) + pl.y * (ang.sin() * r) + pl.z * z
    };

    for iu in 0..u_steps {
        let a0 = a_start + a_sweep * (iu as f32 / u_steps as f32);
        let a1 = a_start + a_sweep * ((iu + 1) as f32 / u_steps as f32);
        let p00 = eval(a0, z_min);
        let p10 = eval(a1, z_min);
        let p11 = eval(a1, z_max);
        let p01 = eval(a0, z_max);
        if let Some(t) = Triangle::new(p00, p10, p11) {
            out.push(t);
        }
        if let Some(t) = Triangle::new(p00, p11, p01) {
            out.push(t);
        }
    }
}

fn tessellate_spherical_face(
    surf_body: &str,
    loops: &[Vec<Vec3>],
    placements: &HashMap<u32, Placement>,
    out: &mut Vec<Triangle>,
) {
    let args = split_args(surf_body);
    let Some(pl) = args.get(1).and_then(|s| parse_ref(s)).and_then(|id| placements.get(&id)).copied() else {
        return;
    };
    let Some(radius) = args.get(2).and_then(|s| s.parse::<f32>().ok()) else {
        return;
    };
    if !radius.is_finite() || radius <= 0.0 {
        return;
    }

    let mut phi_min = f32::INFINITY;
    let mut phi_max = f32::NEG_INFINITY;
    let (_, _, a_start, a_sweep) = compute_axial_angular_bounds(pl, loops);

    for l in loops {
        for &p in l {
            let d = (p - pl.origin).normalize_or(pl.z);
            let phi = d.dot(pl.z).clamp(-1.0, 1.0).asin();
            phi_min = phi_min.min(phi);
            phi_max = phi_max.max(phi);
        }
    }
    if !phi_min.is_finite() || (phi_max - phi_min) < 1e-4 {
        phi_min = -PI * 0.5;
        phi_max = PI * 0.5;
    }
    let u_steps = ((a_sweep.abs() / TAU) * 24.0).ceil().clamp(6.0, 24.0) as usize;
    let v_steps = (((phi_max - phi_min) / PI) * 14.0).ceil().clamp(3.0, 14.0) as usize;

    let eval = |theta: f32, phi: f32| -> Vec3 {
        let cp = phi.cos();
        pl.origin
            + pl.x * (theta.cos() * cp * radius)
            + pl.y * (theta.sin() * cp * radius)
            + pl.z * (phi.sin() * radius)
    };

    for iv in 0..v_steps {
        let p0 = phi_min + (phi_max - phi_min) * (iv as f32 / v_steps as f32);
        let p1 = phi_min + (phi_max - phi_min) * ((iv + 1) as f32 / v_steps as f32);
        for iu in 0..u_steps {
            let t0 = a_start + a_sweep * (iu as f32 / u_steps as f32);
            let t1 = a_start + a_sweep * ((iu + 1) as f32 / u_steps as f32);
            let v00 = eval(t0, p0);
            let v10 = eval(t1, p0);
            let v11 = eval(t1, p1);
            let v01 = eval(t0, p1);
            if let Some(t) = Triangle::new(v00, v10, v11) {
                out.push(t);
            }
            if let Some(t) = Triangle::new(v00, v11, v01) {
                out.push(t);
            }
        }
    }
}

fn tessellate_toroidal_face(
    surf_body: &str,
    loops: &[Vec<Vec3>],
    placements: &HashMap<u32, Placement>,
    out: &mut Vec<Triangle>,
) {
    let args = split_args(surf_body);
    let Some(pl) = args.get(1).and_then(|s| parse_ref(s)).and_then(|id| placements.get(&id)).copied() else {
        return;
    };
    let Some(major_r) = args.get(2).and_then(|s| s.parse::<f32>().ok()) else {
        return;
    };
    let Some(minor_r) = args.get(3).and_then(|s| s.parse::<f32>().ok()) else {
        return;
    };
    if !major_r.is_finite() || !minor_r.is_finite() || minor_r <= 0.0 {
        return;
    }

    let (_, _, u_start, u_sweep) = compute_axial_angular_bounds(pl, loops);
    let mut v_angles = Vec::new();
    for l in loops {
        for &p in l {
            let d = p - pl.origin;
            let px = d.dot(pl.x);
            let py = d.dot(pl.y);
            let pz = d.dot(pl.z);
            let radial = (px * px + py * py).sqrt() - major_r;
            v_angles.push(pz.atan2(radial));
        }
    }
    let (v_start, v_sweep) = angular_span(&v_angles);
    let u_steps = ((u_sweep.abs() / TAU) * 24.0).ceil().clamp(4.0, 24.0) as usize;
    let v_steps = ((v_sweep.abs() / TAU) * 16.0).ceil().clamp(4.0, 16.0) as usize;

    let eval = |u: f32, v: f32| -> Vec3 {
        let r = major_r + minor_r * v.cos();
        pl.origin
            + pl.x * (u.cos() * r)
            + pl.y * (u.sin() * r)
            + pl.z * (minor_r * v.sin())
    };

    for iu in 0..u_steps {
        let u0 = u_start + u_sweep * (iu as f32 / u_steps as f32);
        let u1 = u_start + u_sweep * ((iu + 1) as f32 / u_steps as f32);
        for iv in 0..v_steps {
            let v0 = v_start + v_sweep * (iv as f32 / v_steps as f32);
            let v1 = v_start + v_sweep * ((iv + 1) as f32 / v_steps as f32);
            let p00 = eval(u0, v0);
            let p10 = eval(u1, v0);
            let p11 = eval(u1, v1);
            let p01 = eval(u0, v1);
            if let Some(t) = Triangle::new(p00, p10, p11) {
                out.push(t);
            }
            if let Some(t) = Triangle::new(p00, p11, p01) {
                out.push(t);
            }
        }
    }
}

fn tessellate_bspline_surface(
    ent: &Entity<'_>,
    points: &HashMap<u32, Vec3>,
    out: &mut Vec<Triangle>,
) {
    // Parse control point grid from either simple B_SPLINE_SURFACE_WITH_KNOTS or complex entity
    let cp_list_str = if ent.ty == "B_SPLINE_SURFACE_WITH_KNOTS" {
        let args = split_args(ent.body);
        args.get(3).copied()
    } else {
        // Extract B_SPLINE_SURFACE(...) from complex entity
        let bytes = ent.body.as_bytes();
        let mut i = 0;
        let mut found = None;
        while i < bytes.len() {
            skip_ws(bytes, &mut i);
            let s = i;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            if i == s {
                i += 1;
                continue;
            }
            let name = ent.body[s..i].to_ascii_uppercase();
            skip_ws(bytes, &mut i);
            if i >= bytes.len() || bytes[i] != b'(' {
                continue;
            }
            let bs = i + 1;
            let Some(be) = find_matching_paren(bytes, i) else {
                break;
            };
            if name == "B_SPLINE_SURFACE" {
                let args = split_args(&ent.body[bs..be]);
                found = args.get(2).copied();
                break;
            }
            i = be + 1;
        }
        found
    };

    let Some(grid_str) = cp_list_str else {
        return;
    };
    let trimmed = grid_str.trim();
    let inner = trimmed
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .unwrap_or(trimmed);
    let row_strs = split_args(inner);
    let mut grid: Vec<Vec<Vec3>> = Vec::new();
    for r in row_strs {
        let pts: Vec<Vec3> = parse_refs(r)
            .into_iter()
            .filter_map(|id| points.get(&id).copied())
            .collect();
        if pts.len() >= 2 {
            grid.push(pts);
        }
    }
    if grid.len() < 2 {
        return;
    }
    let cols = grid.iter().map(|r| r.len()).min().unwrap_or(0);
    if cols < 2 {
        return;
    }
    for r in 0..(grid.len() - 1) {
        for c in 0..(cols - 1) {
            let p00 = grid[r][c];
            let p10 = grid[r + 1][c];
            let p11 = grid[r + 1][c + 1];
            let p01 = grid[r][c + 1];
            if let Some(t) = Triangle::new(p00, p10, p11) {
                out.push(t);
            }
            if let Some(t) = Triangle::new(p00, p11, p01) {
                out.push(t);
            }
        }
    }
}

fn tessellate_fallback_loop(pts: &[Vec3], out: &mut Vec<Triangle>) {
    let Some((origin, ax, ay)) = fit_plane_basis(pts) else {
        return;
    };
    let mut p3 = pts.to_vec();
    let mut p2: Vec<[f32; 2]> = p3
        .iter()
        .map(|&p| {
            let d = p - origin;
            [d.dot(ax), d.dot(ay)]
        })
        .collect();
    if polygon_signed_area(&p2) < 0.0 {
        p3.reverse();
        p2.reverse();
    }
    ear_clip_3d(&p3, &p2, out);
}

fn compute_axial_angular_bounds(pl: Placement, loops: &[Vec<Vec3>]) -> (f32, f32, f32, f32) {
    let mut z_min = f32::INFINITY;
    let mut z_max = f32::NEG_INFINITY;
    let mut angles = Vec::new();
    for l in loops {
        for &p in l {
            let d = p - pl.origin;
            let z = d.dot(pl.z);
            z_min = z_min.min(z);
            z_max = z_max.max(z);
            let x = d.dot(pl.x);
            let y = d.dot(pl.y);
            if x * x + y * y > 1e-10 {
                angles.push(y.atan2(x));
            }
        }
    }
    if !z_min.is_finite() || !z_max.is_finite() {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let (start, sweep) = angular_span(&angles);
    (z_min, z_max, start, sweep)
}

/// Finds the tightest circular arc covering a set of angles in [-PI, PI].
fn angular_span(angles: &[f32]) -> (f32, f32) {
    if angles.len() < 2 {
        return (0.0, TAU);
    }
    let mut sorted: Vec<f32> = angles
        .iter()
        .map(|&a| {
            let mut v = a % TAU;
            if v < 0.0 {
                v += TAU;
            }
            v
        })
        .collect();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));

    // Find largest gap between consecutive angles on the circle
    let mut max_gap = 0.0f32;
    let mut gap_end_idx = 0usize;
    for i in 0..sorted.len() {
        let next = if i + 1 < sorted.len() {
            sorted[i + 1]
        } else {
            sorted[0] + TAU
        };
        let gap = next - sorted[i];
        if gap > max_gap {
            max_gap = gap;
            gap_end_idx = (i + 1) % sorted.len();
        }
    }

    // If largest gap is small (<= 45 deg), treat as full 360-degree revolution
    if max_gap <= PI * 0.25 {
        return (0.0, TAU);
    }
    let start = sorted[gap_end_idx];
    let sweep = (TAU - max_gap).clamp(0.05, TAU);
    (start, sweep)
}

// ============================================================================
// 4. 2D Polygon Ear-Clipping & Hole Bridging (for accurate planar CAD faces)
// ============================================================================

fn fit_plane_basis(pts: &[Vec3]) -> Option<(Vec3, Vec3, Vec3)> {
    if pts.len() < 3 {
        return None;
    }
    // Newell's method for robust polygon normal
    let mut n = Vec3::ZERO;
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        n.x += (a.y - b.y) * (a.z + b.z);
        n.y += (a.z - b.z) * (a.x + b.x);
        n.z += (a.x - b.x) * (a.y + b.y);
    }
    let n = n.normalize_or(Vec3::Z);
    let helper = if n.x.abs() < 0.8 { Vec3::X } else { Vec3::Y };
    let ax = n.cross(helper).normalize_or(Vec3::X);
    let ay = n.cross(ax).normalize_or(Vec3::Y);
    Some((pts[0], ax, ay))
}

fn polygon_signed_area(pts: &[[f32; 2]]) -> f32 {
    let mut area = 0.0f32;
    for i in 0..pts.len() {
        let a = pts[i];
        let b = pts[(i + 1) % pts.len()];
        area += a[0] * b[1] - b[0] * a[1];
    }
    area * 0.5
}

fn merge_hole(
    outer_3d: &mut Vec<Vec3>,
    outer_2d: &mut Vec<[f32; 2]>,
    hole_3d: &[Vec3],
    hole_2d: &[[f32; 2]],
) {
    if outer_2d.len() < 3 || hole_2d.len() < 3 {
        return;
    }
    // Find rightmost vertex in hole
    let mut h_idx = 0usize;
    for i in 1..hole_2d.len() {
        if hole_2d[i][0] > hole_2d[h_idx][0] {
            h_idx = i;
        }
    }
    let hp = hole_2d[h_idx];

    // Find closest outer vertex with x >= hp[0] (or simply closest overall)
    let mut best_o = 0usize;
    let mut best_dist = f32::INFINITY;
    for (i, &op) in outer_2d.iter().enumerate() {
        let dx = op[0] - hp[0];
        let dy = op[1] - hp[1];
        let d2 = dx * dx + dy * dy;
        let penalty = if dx < 0.0 { 10.0 } else { 1.0 };
        if d2 * penalty < best_dist {
            best_dist = d2 * penalty;
            best_o = i;
        }
    }

    let mut new_3d = Vec::with_capacity(outer_3d.len() + hole_3d.len() + 2);
    let mut new_2d = Vec::with_capacity(outer_2d.len() + hole_2d.len() + 2);

    new_3d.extend_from_slice(&outer_3d[..=best_o]);
    new_2d.extend_from_slice(&outer_2d[..=best_o]);

    for k in 0..hole_3d.len() {
        let idx = (h_idx + k) % hole_3d.len();
        new_3d.push(hole_3d[idx]);
        new_2d.push(hole_2d[idx]);
    }
    new_3d.push(hole_3d[h_idx]);
    new_2d.push(hole_2d[h_idx]);

    new_3d.extend_from_slice(&outer_3d[best_o..]);
    new_2d.extend_from_slice(&outer_2d[best_o..]);

    *outer_3d = new_3d;
    *outer_2d = new_2d;
}

fn ear_clip_3d(pts_3d: &[Vec3], pts_2d: &[[f32; 2]], out: &mut Vec<Triangle>) {
    let n = pts_3d.len();
    if n < 3 {
        return;
    }
    if n == 3 {
        if let Some(t) = Triangle::new(pts_3d[0], pts_3d[1], pts_3d[2]) {
            out.push(t);
        }
        return;
    }

    let mut indices: Vec<usize> = (0..n).collect();
    let mut guard = n * n;

    while indices.len() > 3 && guard > 0 {
        guard -= 1;
        let m = indices.len();
        let mut clipped = false;
        for i in 0..m {
            let prev = indices[(i + m - 1) % m];
            let curr = indices[i];
            let next = indices[(i + 1) % m];

            let a = pts_2d[prev];
            let b = pts_2d[curr];
            let c = pts_2d[next];

            let cross = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            if cross <= 1e-9 {
                continue;
            }

            let mut contains_other = false;
            for &other in &indices {
                if other == prev || other == curr || other == next {
                    continue;
                }
                if point_in_tri_2d(pts_2d[other], a, b, c) {
                    contains_other = true;
                    break;
                }
            }
            if contains_other {
                continue;
            }

            if let Some(t) = Triangle::new(pts_3d[prev], pts_3d[curr], pts_3d[next]) {
                out.push(t);
            }
            indices.remove(i);
            clipped = true;
            break;
        }

        if !clipped {
            // Degenerate/self-touching polygon fallback: emit remaining fan safely
            for i in 1..indices.len().saturating_sub(1) {
                if let Some(t) =
                    Triangle::new(pts_3d[indices[0]], pts_3d[indices[i]], pts_3d[indices[i + 1]])
                {
                    out.push(t);
                }
            }
            return;
        }
    }

    if indices.len() == 3 {
        if let Some(t) = Triangle::new(pts_3d[indices[0]], pts_3d[indices[1]], pts_3d[indices[2]]) {
            out.push(t);
        }
    }
}

#[inline]
fn point_in_tri_2d(p: [f32; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> bool {
    let c1 = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
    let c2 = (c[0] - b[0]) * (p[1] - b[1]) - (c[1] - b[1]) * (p[0] - b[0]);
    let c3 = (a[0] - c[0]) * (p[1] - c[1]) - (a[1] - c[1]) * (p[0] - c[0]);
    c1 >= -1e-7 && c2 >= -1e-7 && c3 >= -1e-7
}

// ============================================================================
// 5. Wireframe Fallback
// ============================================================================

fn read_edge_wireframe(
    entities: &HashMap<u32, Entity<'_>>,
    points: &HashMap<u32, Vec3>,
    vertices: &HashMap<u32, Vec3>,
    placements: &HashMap<u32, Placement>,
) -> Vec<LineSegment> {
    let mut out = Vec::new();
    for (&id, ent) in entities {
        if ent.ty != "EDGE_CURVE" {
            continue;
        }
        if let Some(pts) = sample_edge_curve(id, entities, points, vertices, placements) {
            for w in pts.windows(2) {
                if out.len() >= MAX_SEGMENTS {
                    return out;
                }
                if (w[0] - w[1]).length_sq() > 1e-10 {
                    out.push(LineSegment { a: w[0], b: w[1] });
                }
            }
        }
    }
    out
}
