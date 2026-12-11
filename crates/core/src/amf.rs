use quick_xml::events::Event;
use quick_xml::Reader;

use crate::mesh::{add_polygon_fan, MeshData, UpAxis, Vec3, MAX_TRIANGLES};

pub fn parse_amf(data: &[u8]) -> Result<MeshData, String> {
    let mut reader = Reader::from_reader(data);
    reader.config_mut().trim_text(true);

    let mut vertices: Vec<Vec3> = Vec::new();
    let mut triangles = Vec::new();

    let mut in_vertex = false;
    let mut in_triangle = false;
    let mut current_tag = String::new();

    let (mut vx, mut vy, mut vz) = (0.0f32, 0.0f32, 0.0f32);
    let (mut v1, mut v2, mut v3) = (0usize, 0usize, 0usize);
    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let qn = e.name();
                let local = local_name(qn.as_ref());
                match local {
                    b"vertex" => {
                        in_vertex = true;
                        vx = 0.0;
                        vy = 0.0;
                        vz = 0.0;
                    }
                    b"triangle" => {
                        in_triangle = true;
                        v1 = 0;
                        v2 = 0;
                        v3 = 0;
                    }
                    _ => {
                        current_tag = String::from_utf8_lossy(local).to_ascii_lowercase();
                    }
                }
            }
            Ok(Event::Text(e)) => {
                if let Ok(text) = e.unescape() {
                    let s = text.trim();
                    if in_vertex {
                        match current_tag.as_str() {
                            "x" => vx = s.parse().unwrap_or(0.0),
                            "y" => vy = s.parse().unwrap_or(0.0),
                            "z" => vz = s.parse().unwrap_or(0.0),
                            _ => {}
                        }
                    } else if in_triangle {
                        match current_tag.as_str() {
                            "v1" => v1 = s.parse().unwrap_or(0),
                            "v2" => v2 = s.parse().unwrap_or(0),
                            "v3" => v3 = s.parse().unwrap_or(0),
                            _ => {}
                        }
                    }
                }
            }
            Ok(Event::End(e)) => {
                let qn = e.name();
                let local = local_name(qn.as_ref());
                match local {
                    b"vertex" => {
                        in_vertex = false;
                        if vertices.len() < MAX_TRIANGLES * 3 {
                            vertices.push(Vec3::new(vx, vy, vz));
                        }
                    }
                    b"triangle" => {
                        in_triangle = false;
                        if triangles.len() < MAX_TRIANGLES {
                            add_polygon_fan(&mut triangles, &vertices, &[v1, v2, v3]);
                        }
                    }
                    _ => current_tag.clear(),
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => return Err("Malformed AMF XML.".to_string()),
            _ => {}
        }
        buf.clear();
    }

    MeshData::new(triangles, Vec::new(), UpAxis::ZUp)
}

fn local_name(full: &[u8]) -> &[u8] {
    match full.iter().rposition(|&b| b == b':') {
        Some(pos) => &full[pos + 1..],
        None => full,
    }
}
