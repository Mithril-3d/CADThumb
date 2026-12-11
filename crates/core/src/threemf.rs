use std::collections::HashMap;
use std::io::{Cursor, Read};

use quick_xml::events::Event;
use quick_xml::Reader;
use zip::ZipArchive;

use crate::image_decode::decode_image_bytes;
use crate::mesh::{
    add_polygon_fan, Mat4, MeshData, ThumbnailContent, Triangle, UpAxis, Vec3, MAX_TRIANGLES,
};

const MAX_MODEL_XML_BYTES: u64 = 32 * 1024 * 1024;
const MAX_THUMB_BYTES: u64 = 16 * 1024 * 1024;
const MAX_COMPONENT_DEPTH: usize = 16;

struct ObjectDef {
    vertices: Vec<Vec3>,
    faces: Vec<[usize; 3]>,
    components: Vec<ComponentRef>,
}

struct ComponentRef {
    object_id: String,
    path: Option<String>,
    transform: Mat4,
}

struct ModelDoc {
    objects: HashMap<String, ObjectDef>,
    build_items: Vec<ComponentRef>,
}

pub fn parse_3mf(data: &[u8]) -> Result<ThumbnailContent, String> {
    let mut archive =
        ZipArchive::new(Cursor::new(data)).map_err(|_| "Invalid 3MF ZIP archive.".to_string())?;

    // 1. Prefer high-res embedded thumbnail if present (PrusaSlicer, Bambu Studio, OrcaSlicer, Cura)
    if let Some(img) = try_extract_embedded_thumbnail(&mut archive) {
        return Ok(ThumbnailContent::EmbeddedImage(img));
    }

    // 2. Otherwise parse 3D model XMLs (supporting both standard and Production Extension)
    let mut model_paths = Vec::new();
    for i in 0..archive.len() {
        if let Ok(entry) = archive.by_index(i) {
            let name = entry.name().to_string();
            if name.to_ascii_lowercase().ends_with(".model") {
                model_paths.push(name);
            }
        }
    }
    if model_paths.is_empty() {
        return Err("3MF archive contains no .model file.".to_string());
    }

    // Main model is usually 3D/3dmodel.model or the shortest .model path
    model_paths.sort_by_key(|p| {
        let low = p.to_ascii_lowercase();
        let is_main = low == "3d/3dmodel.model" || low == "/3d/3dmodel.model";
        (!is_main, p.len())
    });

    let mut docs: HashMap<String, ModelDoc> = HashMap::new();
    let mut total_xml_bytes = 0u64;
    for path in &model_paths {
        let mut entry = archive
            .by_name(path)
            .map_err(|_| "Failed to open 3MF model entry.".to_string())?;
        let remaining = MAX_MODEL_XML_BYTES.saturating_sub(total_xml_bytes);
        if remaining == 0 {
            break;
        }
        // Defend against ZIP bombs by bounding actual decompressed bytes read (not header length)
        let mut buf = Vec::new();
        entry
            .by_ref()
            .take(remaining + 1)
            .read_to_end(&mut buf)
            .map_err(|_| "Failed to read 3MF model XML.".to_string())?;
        if (buf.len() as u64) > remaining {
            return Err("Decompressed 3MF model exceeds safety limit.".to_string());
        }
        total_xml_bytes += buf.len() as u64;
        if let Ok(doc) = parse_model_xml(&buf) {
            docs.insert(normalize_zip_path(path), doc);
        }
    }

    let root_key = normalize_zip_path(&model_paths[0]);
    let mut triangles = Vec::new();
    if let Some(root) = docs.get(&root_key) {
        if !root.build_items.is_empty() {
            for item in &root.build_items {
                let target_doc = item
                    .path
                    .as_deref()
                    .map(normalize_zip_path)
                    .unwrap_or_else(|| root_key.clone());
                emit_object(
                    &docs,
                    &target_doc,
                    &item.object_id,
                    item.transform,
                    0,
                    &mut triangles,
                );
            }
        } else {
            for id in root.objects.keys() {
                emit_object(&docs, &root_key, id, Mat4::IDENTITY, 0, &mut triangles);
            }
        }
    }

    // Fallback: if root build referenced nothing, render all meshes across all .model files
    if triangles.is_empty() {
        for (doc_key, doc) in &docs {
            for id in doc.objects.keys() {
                emit_object(&docs, doc_key, id, Mat4::IDENTITY, 0, &mut triangles);
            }
        }
    }

    Ok(ThumbnailContent::Mesh(MeshData::new(
        triangles,
        Vec::new(),
        UpAxis::ZUp,
    )?))
}

fn try_extract_embedded_thumbnail(archive: &mut ZipArchive<Cursor<&[u8]>>) -> Option<crate::mesh::RgbaImage> {
    let mut candidates: Vec<(usize, String)> = Vec::new();
    for i in 0..archive.len() {
        if let Ok(entry) = archive.by_index(i) {
            let name = entry.name().to_string();
            let low = name.to_ascii_lowercase();
            let is_img = low.ends_with(".png") || low.ends_with(".jpg") || low.ends_with(".jpeg");
            if is_img
                && (low.contains("thumbnail")
                    || low.contains("plate_1")
                    || low.starts_with("metadata/"))
            {
                let priority = if low.contains("plate_1.png") {
                    0
                } else if low.contains("thumbnail") {
                    1
                } else {
                    2
                };
                candidates.push((priority, name));
            }
        }
    }
    candidates.sort_by_key(|(prio, name)| (*prio, name.len()));

    let mut best: Option<crate::mesh::RgbaImage> = None;
    let mut best_area = 0u64;
    for (_, name) in candidates.into_iter().take(6) {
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
    best
}

fn normalize_zip_path(p: &str) -> String {
    p.trim_start_matches('/').replace('\\', "/").to_ascii_lowercase()
}

fn emit_object(
    docs: &HashMap<String, ModelDoc>,
    doc_key: &str,
    object_id: &str,
    transform: Mat4,
    depth: usize,
    out: &mut Vec<Triangle>,
) {
    if depth > MAX_COMPONENT_DEPTH || out.len() >= MAX_TRIANGLES {
        return;
    }
    let Some(doc) = docs.get(doc_key) else {
        return;
    };
    let Some(obj) = doc.objects.get(object_id) else {
        return;
    };

    if !obj.vertices.is_empty() && !obj.faces.is_empty() {
        let transformed: Vec<Vec3> = obj
            .vertices
            .iter()
            .map(|&v| transform.transform_point(v))
            .collect();
        for f in &obj.faces {
            if out.len() >= MAX_TRIANGLES {
                return;
            }
            add_polygon_fan(out, &transformed, f);
        }
    }

    for comp in &obj.components {
        let child_doc = comp
            .path
            .as_deref()
            .map(normalize_zip_path)
            .unwrap_or_else(|| doc_key.to_string());
        let combined = transform.mul_mat(comp.transform);
        emit_object(docs, &child_doc, &comp.object_id, combined, depth + 1, out);
    }
}

fn parse_model_xml(xml: &[u8]) -> Result<ModelDoc, String> {
    let mut reader = Reader::from_reader(xml);
    reader.config_mut().trim_text(true);

    let mut objects: HashMap<String, ObjectDef> = HashMap::new();
    let mut build_items: Vec<ComponentRef> = Vec::new();
    let mut current_obj_id: Option<String> = None;
    let mut current_obj: Option<ObjectDef> = None;
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let qn = e.name();
                let local = local_name(qn.as_ref());
                match local {
                    b"object" => {
                        if let Some(id) = attr_str(&e, b"id") {
                            current_obj_id = Some(id);
                            current_obj = Some(ObjectDef {
                                vertices: Vec::new(),
                                faces: Vec::new(),
                                components: Vec::new(),
                            });
                        }
                    }
                    b"vertex" => {
                        if let Some(obj) = current_obj.as_mut() {
                            if let Some(v) = parse_vertex_attrs(&e) {
                                obj.vertices.push(v);
                            }
                        }
                    }
                    b"triangle" => {
                        if let Some(obj) = current_obj.as_mut() {
                            if let Some(f) = parse_triangle_attrs(&e) {
                                obj.faces.push(f);
                            }
                        }
                    }
                    b"component" => {
                        if let Some(obj) = current_obj.as_mut() {
                            if let Some(c) = parse_component_attrs(&e) {
                                obj.components.push(c);
                            }
                        }
                    }
                    b"item" => {
                        if let Some(c) = parse_component_attrs(&e) {
                            build_items.push(c);
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) => {
                let qn = e.name();
                let local = local_name(qn.as_ref());
                match local {
                    b"vertex" => {
                        if let Some(obj) = current_obj.as_mut() {
                            if let Some(v) = parse_vertex_attrs(&e) {
                                obj.vertices.push(v);
                            }
                        }
                    }
                    b"triangle" => {
                        if let Some(obj) = current_obj.as_mut() {
                            if let Some(f) = parse_triangle_attrs(&e) {
                                obj.faces.push(f);
                            }
                        }
                    }
                    b"component" => {
                        if let Some(obj) = current_obj.as_mut() {
                            if let Some(c) = parse_component_attrs(&e) {
                                obj.components.push(c);
                            }
                        }
                    }
                    b"item" => {
                        if let Some(c) = parse_component_attrs(&e) {
                            build_items.push(c);
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::End(e)) => {
                if local_name(e.name().as_ref()) == b"object" {
                    if let (Some(id), Some(obj)) = (current_obj_id.take(), current_obj.take()) {
                        objects.insert(id, obj);
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => return Err("Malformed 3MF XML.".to_string()),
            _ => {}
        }
        buf.clear();
    }

    Ok(ModelDoc {
        objects,
        build_items,
    })
}

fn local_name(full: &[u8]) -> &[u8] {
    match full.iter().rposition(|&b| b == b':') {
        Some(pos) => &full[pos + 1..],
        None => full,
    }
}

fn attr_str(e: &quick_xml::events::BytesStart<'_>, target: &[u8]) -> Option<String> {
    for attr in e.attributes().flatten() {
        if local_name(attr.key.as_ref()) == target {
            return std::str::from_utf8(attr.value.as_ref())
                .ok()
                .map(|s| s.to_string());
        }
    }
    None
}

fn parse_vertex_attrs(e: &quick_xml::events::BytesStart<'_>) -> Option<Vec3> {
    let mut x = None;
    let mut y = None;
    let mut z = None;
    for attr in e.attributes().flatten() {
        let key = local_name(attr.key.as_ref());
        let val = std::str::from_utf8(attr.value.as_ref()).ok()?;
        match key {
            b"x" => x = val.parse::<f32>().ok(),
            b"y" => y = val.parse::<f32>().ok(),
            b"z" => z = val.parse::<f32>().ok(),
            _ => {}
        }
    }
    Some(Vec3::new(x?, y?, z?))
}

fn parse_triangle_attrs(e: &quick_xml::events::BytesStart<'_>) -> Option<[usize; 3]> {
    let mut v1 = None;
    let mut v2 = None;
    let mut v3 = None;
    for attr in e.attributes().flatten() {
        let key = local_name(attr.key.as_ref());
        let val = std::str::from_utf8(attr.value.as_ref()).ok()?;
        match key {
            b"v1" => v1 = val.parse::<usize>().ok(),
            b"v2" => v2 = val.parse::<usize>().ok(),
            b"v3" => v3 = val.parse::<usize>().ok(),
            _ => {}
        }
    }
    Some([v1?, v2?, v3?])
}

fn parse_component_attrs(e: &quick_xml::events::BytesStart<'_>) -> Option<ComponentRef> {
    let mut object_id = None;
    let mut path = None;
    let mut transform = Mat4::IDENTITY;
    for attr in e.attributes().flatten() {
        let key = local_name(attr.key.as_ref());
        let Ok(val) = std::str::from_utf8(attr.value.as_ref()) else {
            continue;
        };
        match key {
            b"objectid" => object_id = Some(val.to_string()),
            b"path" => path = Some(val.to_string()),
            b"transform" => transform = parse_transform(val),
            _ => {}
        }
    }
    Some(ComponentRef {
        object_id: object_id?,
        path,
        transform,
    })
}

fn parse_transform(s: &str) -> Mat4 {
    let mut nums = [0.0f32; 12];
    let mut count = 0;
    for tok in s.split_ascii_whitespace() {
        if count >= 12 {
            return Mat4::IDENTITY;
        }
        let Ok(v) = tok.parse::<f32>() else {
            return Mat4::IDENTITY;
        };
        if !v.is_finite() {
            return Mat4::IDENTITY;
        }
        nums[count] = v;
        count += 1;
    }
    if count != 12 {
        return Mat4::IDENTITY;
    }
    Mat4::from_3mf_12(&nums)
}
