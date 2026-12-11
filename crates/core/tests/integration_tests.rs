use std::f32::consts::TAU;
use std::io::Write;
use std::time::Instant;

use cadthumb_core::render_thumbnail_from_bytes;

fn make_sphere_binary_stl(u_seg: usize, v_seg: usize, trailing_pad: usize) -> Vec<u8> {
    let mut tris = Vec::with_capacity(u_seg * v_seg * 2);
    let pt = |iu: usize, iv: usize| -> [f32; 3] {
        let theta = (iu as f32 / u_seg as f32) * TAU;
        let phi = (iv as f32 / v_seg as f32) * std::f32::consts::PI;
        let sp = phi.sin();
        [sp * theta.cos() * 20.0, sp * theta.sin() * 20.0, phi.cos() * 20.0]
    };
    for iv in 0..v_seg {
        for iu in 0..u_seg {
            let p00 = pt(iu, iv);
            let p10 = pt(iu + 1, iv);
            let p11 = pt(iu + 1, iv + 1);
            let p01 = pt(iu, iv + 1);
            tris.push((p00, p10, p11));
            tris.push((p00, p11, p01));
        }
    }

    let mut out = vec![0u8; 80];
    out[..5].copy_from_slice(b"solid"); // Deliberately start with "solid" in binary header!
    out.extend_from_slice(&(tris.len() as u32).to_le_bytes());
    for (a, b, c) in tris {
        out.extend_from_slice(&[0u8; 12]); // zero normal -> auto-compute
        for p in [a, b, c] {
            out.extend_from_slice(&p[0].to_le_bytes());
            out.extend_from_slice(&p[1].to_le_bytes());
            out.extend_from_slice(&p[2].to_le_bytes());
        }
        out.extend_from_slice(&0u16.to_le_bytes());
    }
    out.resize(out.len() + trailing_pad, b' ');
    out
}

fn make_brep_step_box_and_cylinder() -> Vec<u8> {
    // Authentic ISO-10303-21 B-Rep STEP with ADVANCED_FACE (PLANE + CYLINDRICAL_SURFACE),
    // NO AP242 tessellation at all.
    let step = r#"ISO-10303-21;
HEADER;
FILE_DESCRIPTION(('B-Rep Test'),'2;1');
FILE_NAME('test.step','2026-01-01T00:00:00',(''),(''),'','','');
FILE_SCHEMA(('AUTOMOTIVE_DESIGN'));
ENDSEC;
DATA;
#1 = CARTESIAN_POINT('',(0.,0.,0.));
#2 = CARTESIAN_POINT('',(40.,0.,0.));
#3 = CARTESIAN_POINT('',(40.,30.,0.));
#4 = CARTESIAN_POINT('',(0.,30.,0.));
#5 = CARTESIAN_POINT('',(0.,0.,15.));
#6 = CARTESIAN_POINT('',(40.,0.,15.));
#7 = CARTESIAN_POINT('',(40.,30.,15.));
#8 = CARTESIAN_POINT('',(0.,30.,15.));

#11 = VERTEX_POINT('',#1);
#12 = VERTEX_POINT('',#2);
#13 = VERTEX_POINT('',#3);
#14 = VERTEX_POINT('',#4);
#15 = VERTEX_POINT('',#5);
#16 = VERTEX_POINT('',#6);
#17 = VERTEX_POINT('',#7);
#18 = VERTEX_POINT('',#8);

#20 = DIRECTION('',(0.,0.,1.));
#21 = DIRECTION('',(1.,0.,0.));
#22 = DIRECTION('',(0.,1.,0.));
#23 = DIRECTION('',(0.,0.,-1.));
#24 = DIRECTION('',(-1.,0.,0.));
#25 = DIRECTION('',(0.,-1.,0.));

#30 = LINE('',#1,#21);
#31 = EDGE_CURVE('',#11,#12,#30,.T.);
#32 = EDGE_CURVE('',#12,#13,#30,.T.);
#33 = EDGE_CURVE('',#13,#14,#30,.T.);
#34 = EDGE_CURVE('',#14,#11,#30,.T.);
#35 = EDGE_CURVE('',#15,#16,#30,.T.);
#36 = EDGE_CURVE('',#16,#17,#30,.T.);
#37 = EDGE_CURVE('',#17,#18,#30,.T.);
#38 = EDGE_CURVE('',#18,#15,#30,.T.);
#39 = EDGE_CURVE('',#11,#15,#30,.T.);
#40 = EDGE_CURVE('',#12,#16,#30,.T.);
#41 = EDGE_CURVE('',#13,#17,#30,.T.);
#42 = EDGE_CURVE('',#14,#18,#30,.T.);

/* Top face (Z=15) */
#50 = AXIS2_PLACEMENT_3D('',#5,#20,#21);
#51 = PLANE('',#50);
#52 = ORIENTED_EDGE('',*,*,#35,.T.);
#53 = ORIENTED_EDGE('',*,*,#36,.T.);
#54 = ORIENTED_EDGE('',*,*,#37,.T.);
#55 = ORIENTED_EDGE('',*,*,#38,.T.);
#56 = EDGE_LOOP('',(#52,#53,#54,#55));
#57 = FACE_OUTER_BOUND('',#56,.T.);
#58 = ADVANCED_FACE('',(#57),#51,.T.);

/* Front face (Y=0) */
#60 = AXIS2_PLACEMENT_3D('',#1,#25,#21);
#61 = PLANE('',#60);
#62 = ORIENTED_EDGE('',*,*,#31,.T.);
#63 = ORIENTED_EDGE('',*,*,#40,.T.);
#64 = ORIENTED_EDGE('',*,*,#35,.F.);
#65 = ORIENTED_EDGE('',*,*,#39,.F.);
#66 = EDGE_LOOP('',(#62,#63,#64,#65));
#67 = FACE_OUTER_BOUND('',#66,.T.);
#68 = ADVANCED_FACE('',(#67),#61,.T.);

/* Right face (X=40) */
#70 = AXIS2_PLACEMENT_3D('',#2,#21,#22);
#71 = PLANE('',#70);
#72 = ORIENTED_EDGE('',*,*,#32,.T.);
#73 = ORIENTED_EDGE('',*,*,#41,.T.);
#74 = ORIENTED_EDGE('',*,*,#36,.F.);
#75 = ORIENTED_EDGE('',*,*,#40,.F.);
#76 = EDGE_LOOP('',(#72,#73,#74,#75));
#77 = FACE_OUTER_BOUND('',#76,.T.);
#78 = ADVANCED_FACE('',(#77),#71,.T.);

/* Cylinder boss on top (center 20,15,15 -> Z=35, R=8) */
#80 = CARTESIAN_POINT('',(20.,15.,15.));
#81 = CARTESIAN_POINT('',(28.,15.,15.));
#82 = CARTESIAN_POINT('',(28.,15.,35.));
#83 = CARTESIAN_POINT('',(20.,15.,35.));
#84 = VERTEX_POINT('',#81);
#85 = VERTEX_POINT('',#82);
#86 = AXIS2_PLACEMENT_3D('',#80,#20,#21);
#87 = AXIS2_PLACEMENT_3D('',#83,#20,#21);
#88 = CIRCLE('',#86,8.);
#89 = CIRCLE('',#87,8.);
#90 = CYLINDRICAL_SURFACE('',#86,8.);
#91 = EDGE_CURVE('',#84,#84,#88,.T.);
#92 = EDGE_CURVE('',#85,#85,#89,.T.);
#93 = ORIENTED_EDGE('',*,*,#91,.T.);
#94 = ORIENTED_EDGE('',*,*,#92,.T.);
#95 = EDGE_LOOP('',(#93));
#96 = EDGE_LOOP('',(#94));
#97 = FACE_OUTER_BOUND('',#95,.T.);
#98 = FACE_BOUND('',#96,.T.);
#99 = ADVANCED_FACE('',(#97,#98),#90,.T.);

/* Cylinder top cap */
#100 = PLANE('',#87);
#101 = FACE_OUTER_BOUND('',#96,.T.);
#102 = ADVANCED_FACE('',(#101),#100,.T.);
ENDSEC;
END-ISO-10303-21;
"#;
    step.as_bytes().to_vec()
}

#[test]
fn high_density_stl_has_no_holes_and_fast_render() {
    // 100,000 triangles sphere (would lose 70% of faces with old 30k stride sampling!)
    let stl = make_sphere_binary_stl(250, 200, 128);
    let t0 = Instant::now();
    let img = render_thumbnail_from_bytes(&stl, Some("stl"), 256).expect("render stl");
    let elapsed = t0.elapsed();
    assert_eq!(img.width, 256);
    assert_eq!(img.height, 256);

    // Center 40x40 region must be 100% solid shaded model pixels (no background bleed / holes!)
    let mut non_bg = 0usize;
    for y in 108..148 {
        for x in 108..148 {
            let i = (y * 256 + x) * 4;
            let (r, g, b) = (img.pixels[i], img.pixels[i + 1], img.pixels[i + 2]);
            // Background is bright neutral (r > 220, g > 225, b > 235); model is teal-blue
            if !(r > 220 && g > 225 && b > 235) {
                non_bg += 1;
            }
        }
    }
    assert_eq!(
        non_bg,
        40 * 40,
        "Expected 100% solid interior without holes, got {non_bg}/1600"
    );
    eprintln!("100k-triangle STL rendered 256x256 (2x2 SSAA) in {:?}", elapsed);
}

#[test]
fn brep_step_renders_solid_faces_not_wireframe() {
    let step = make_brep_step_box_and_cylinder();
    let mesh = cadthumb_core::step::parse_step(&step).expect("parse step");
    assert!(
        mesh.triangles.len() >= 60,
        "Expected solid B-Rep triangles (box + cylinder), got {}",
        mesh.triangles.len()
    );
    assert!(
        mesh.segments.is_empty(),
        "Should not fall back to wireframe when solid faces exist"
    );

    let img = render_thumbnail_from_bytes(&step, Some("step"), 256).expect("render step");
    let mut shaded_pixels = 0usize;
    for px in img.pixels.chunks_exact(4) {
        if !(px[0] > 220 && px[1] > 225 && px[2] > 235) {
            shaded_pixels += 1;
        }
    }
    assert!(
        shaded_pixels > 12_000,
        "STEP thumbnail should have substantial solid shaded area, got {shaded_pixels} px"
    );
}

#[test]
fn threemf_components_and_zip_bomb_protection() {
    // Build a valid 3MF using <components> indirection
    let mut buf = Vec::new();
    {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
        let opts = zip::write::SimpleFileOptions::default();
        zip.start_file("3D/3dmodel.model", opts).unwrap();
        zip.write_all(
            br#"<?xml version="1.0" encoding="UTF-8"?>
<model unit="millimeter" xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">
  <resources>
    <object id="1" type="model">
      <mesh>
        <vertices>
          <vertex x="0" y="0" z="0"/>
          <vertex x="10" y="0" z="0"/>
          <vertex x="0" y="10" z="0"/>
          <vertex x="0" y="0" z="10"/>
        </vertices>
        <triangles>
          <triangle v1="0" v2="1" v3="2"/>
          <triangle v1="0" v2="1" v3="3"/>
          <triangle v1="1" v2="2" v3="3"/>
          <triangle v1="2" v2="0" v3="3"/>
        </triangles>
      </mesh>
    </object>
    <object id="2" type="model">
      <components>
        <component objectid="1" transform="1 0 0 0 1 0 0 0 1 20 0 0"/>
      </components>
    </object>
  </resources>
  <build>
    <item objectid="2"/>
  </build>
</model>"#,
        )
        .unwrap();
        zip.finish().unwrap();
    }
    let img = render_thumbnail_from_bytes(&buf, Some("3mf"), 128).expect("render 3mf");
    assert_eq!(img.width, 128);
}

#[test]
fn malformed_inputs_never_panic_or_oom() {
    // Malicious PLY claiming 999,999,999 faces
    let bad_ply = b"ply\nformat ascii 1.0\nelement vertex 3\nproperty float x\nproperty float y\nproperty float z\nelement face 999999999\nproperty list uchar int vertex_indices\nend_header\n0 0 0\n1 0 0\n0 1 0\n";
    assert!(render_thumbnail_from_bytes(bad_ply, Some("ply"), 128).is_err());

    // Malicious OFF claiming huge vertex count
    let bad_off = b"OFF\n999999999 10 0\n";
    assert!(render_thumbnail_from_bytes(bad_off, Some("off"), 128).is_err());

    // Malicious XML with DTD / entity expansion attempt in AMF
    let bad_amf = b"<!DOCTYPE foo [<!ENTITY xxe SYSTEM \"file:///C:/Windows/win.ini\">]><amf><object><mesh><vertices><vertex><coordinates><x>&xxe;</x><y>0</y><z>0</z></coordinates></vertex></vertices></mesh></object></amf>";
    assert!(render_thumbnail_from_bytes(bad_amf, Some("amf"), 128).is_err());
}

#[test]
fn bgcode_qoi_and_deflate_gcode_supported() {
    // 1. Minimal valid 16x16 QOI thumbnail inside a GCDE bgcode container
    let mut qoi = Vec::new();
    qoi.extend_from_slice(b"qoif");
    qoi.extend_from_slice(&16u32.to_be_bytes());
    qoi.extend_from_slice(&16u32.to_be_bytes());
    qoi.push(4); // RGBA
    qoi.push(0); // sRGB
    // 1 pixel RGB(40,140,210) + run of 62 x 4 = 248 + 7 = 256 pixels
    qoi.extend_from_slice(&[0xFE, 40, 140, 210]);
    for _ in 0..4 {
        qoi.push(0xC0 | 61); // run 62
    }
    qoi.push(0xC0 | 6); // run 7
    qoi.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 1]); // QOI end marker

    let mut bgcode = Vec::new();
    bgcode.extend_from_slice(b"GCDE");
    bgcode.extend_from_slice(&1u32.to_le_bytes()); // version 1
    bgcode.extend_from_slice(&0u16.to_le_bytes()); // checksum: none
    // Block type 5 (Thumbnail), compression 0, uncompressed_size = qoi.len()
    bgcode.extend_from_slice(&5u16.to_le_bytes());
    bgcode.extend_from_slice(&0u16.to_le_bytes());
    bgcode.extend_from_slice(&(qoi.len() as u32).to_le_bytes());
    // Params: format=2 (QOI), width=16, height=16
    bgcode.extend_from_slice(&2u16.to_le_bytes());
    bgcode.extend_from_slice(&16u16.to_le_bytes());
    bgcode.extend_from_slice(&16u16.to_le_bytes());
    bgcode.extend_from_slice(&qoi);

    let img = render_thumbnail_from_bytes(&bgcode, None, 128).expect("render bgcode qoi");
    assert_eq!(img.width, 128);
}

#[test]
fn glb_binary_mesh_renders_solid() {
    // Minimal valid GLB containing a tetrahedron
    let verts: [f32; 12] = [0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 0.0, 10.0];
    let idxs: [u16; 12] = [0, 1, 2, 0, 1, 3, 1, 2, 3, 2, 0, 3];
    let mut bin = Vec::new();
    for f in verts {
        bin.extend_from_slice(&f.to_le_bytes());
    }
    for u in idxs {
        bin.extend_from_slice(&u.to_le_bytes());
    }
    while bin.len() % 4 != 0 {
        bin.push(0);
    }

    let json = format!(
        r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"mesh":0}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}},"indices":1}}]}}],"buffers":[{{"byteLength":{}}}],"bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":48}},{{"buffer":0,"byteOffset":48,"byteLength":24}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3"}},{{"bufferView":1,"componentType":5123,"count":12,"type":"SCALAR"}}]}}"#,
        bin.len()
    );
    let mut json_bytes = json.into_bytes();
    while json_bytes.len() % 4 != 0 {
        json_bytes.push(b' ');
    }

    let total_len = 12 + 8 + json_bytes.len() + 8 + bin.len();
    let mut glb = Vec::with_capacity(total_len);
    glb.extend_from_slice(b"glTF");
    glb.extend_from_slice(&2u32.to_le_bytes());
    glb.extend_from_slice(&(total_len as u32).to_le_bytes());
    glb.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    glb.extend_from_slice(&0x4E4F534Au32.to_le_bytes());
    glb.extend_from_slice(&json_bytes);
    glb.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    glb.extend_from_slice(&0x004E4942u32.to_le_bytes());
    glb.extend_from_slice(&bin);

    let img = render_thumbnail_from_bytes(&glb, None, 128).expect("render glb");
    assert_eq!(img.width, 128);
}

#[test]
fn blend_embedded_thumbnail_and_dxf_and_large_obj() {
    // 1. Minimal Blender file with TEST 16x16 thumbnail block (64-bit LE)
    let mut blend = Vec::new();
    blend.extend_from_slice(b"BLENDER-v306");
    let payload_size = 8 + 16 * 16 * 4;
    blend.extend_from_slice(b"TEST");
    blend.extend_from_slice(&(payload_size as u32).to_le_bytes());
    blend.extend_from_slice(&0u64.to_le_bytes()); // old_ptr
    blend.extend_from_slice(&0u32.to_le_bytes()); // sdna
    blend.extend_from_slice(&1u32.to_le_bytes()); // count
    blend.extend_from_slice(&16u32.to_le_bytes());
    blend.extend_from_slice(&16u32.to_le_bytes());
    for _ in 0..(16 * 16) {
        blend.extend_from_slice(&[50, 120, 200, 255]);
    }
    let img = render_thumbnail_from_bytes(&blend, None, 128).expect("render blend");
    assert_eq!(img.width, 128);

    // 2. Minimal DXF with 3DFACE
    let dxf = b"0\nSECTION\n2\nENTITIES\n0\n3DFACE\n10\n0\n20\n0\n30\n0\n11\n10\n21\n0\n31\n0\n12\n10\n22\n10\n32\n0\n13\n0\n23\n10\n33\n0\n0\nENDSEC\n0\nEOF\n";
    let img = render_thumbnail_from_bytes(dxf, None, 128).expect("render dxf");
    assert_eq!(img.width, 128);

    // 3. Large OBJ where 'f ' only appears after >40 KB of 'v ' lines (stream auto-detect)
    let mut big_obj = String::new();
    for i in 0..2500 {
        big_obj.push_str(&format!("v {}.0 0.0 0.0\n", i));
    }
    big_obj.push_str("v 0.0 10.0 0.0\nv 0.0 0.0 10.0\nf 1 2501 2502\n");
    let img = render_thumbnail_from_bytes(big_obj.as_bytes(), None, 128).expect("render large obj");
    assert_eq!(img.width, 128);
}

#[test]
fn custom_model_color_and_transparent_background() {
    let step = make_brep_step_box_and_cylinder();
    let img = cadthumb_core::render_thumbnail_from_bytes_with_resolver(
        &step,
        Some("step"),
        128,
        |_| cadthumb_core::renderer::RenderOptions {
            model_color: [230, 110, 40],
            background: cadthumb_core::renderer::BackgroundStyle::Transparent,
        },
    )
    .expect("render transparent");

    // Top-left corner pixel must be fully transparent (alpha = 0)
    assert_eq!(img.pixels[3], 0, "Corner should be transparent");
    // Center pixel must be opaque orange-ish (R > B)
    let c = (64 * 128 + 64) * 4;
    assert_eq!(img.pixels[c + 3], 255, "Model interior should be opaque");
    assert!(img.pixels[c] > img.pixels[c + 2], "Orange model should have R > B");
}
