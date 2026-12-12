pub mod amf;
pub mod bgcode;
pub mod blend;
pub mod compound;
pub mod detect;
pub mod dxf;
pub mod gcode;
pub mod gltf;
pub mod image_decode;
pub mod mesh;
pub mod obj;
pub mod off;
pub mod ply;
pub mod renderer;
pub mod step;
pub mod stl;
pub mod threemf;
pub mod zip_preview;

use std::fs::File;
use std::io::Read;
use std::path::Path;

use crate::detect::{detect_by_extension, detect_from_bytes, FileFormat};
use crate::mesh::{RgbaImage, ThumbnailContent, MAX_INPUT_BYTES};
use crate::renderer::{BackgroundStyle, RenderOptions};

/// Default model color per format so users can immediately distinguish file types.
pub fn default_color_for_format(format: FileFormat) -> [u8; 3] {
    match format {
        FileFormat::Stl => [58, 148, 204],     // Steel Blue
        FileFormat::Step => [46, 168, 128],    // CAD Emerald
        FileFormat::ThreeMf => [74, 134, 232], // Royal Blue
        FileFormat::Obj => [224, 122, 56],     // Warm Orange
        FileFormat::Ply => [156, 102, 204],    // Violet
        FileFormat::Amf => [62, 166, 184],     // Teal
        FileFormat::Off => [120, 144, 156],    // Slate
        FileFormat::GCode | FileFormat::Bgcode => [217, 110, 62], // Filament Orange
        FileFormat::Gltf => [94, 156, 211],    // Sky Blue
        FileFormat::Dxf => [52, 130, 196],     // Blueprint Blue
        FileFormat::ZipPreview | FileFormat::Blend | FileFormat::Compound => [58, 148, 204],
    }
}

/// Canonical config key for per-format color lookup in registry/config.
pub fn color_key_for_format(format: FileFormat) -> &'static str {
    match format {
        FileFormat::Stl => "stl",
        FileFormat::ThreeMf => "3mf",
        FileFormat::Step => "step",
        FileFormat::Obj => "obj",
        FileFormat::Ply => "ply",
        FileFormat::Amf => "amf",
        FileFormat::Off => "off",
        FileFormat::GCode => "gcode",
        FileFormat::Bgcode => "bgcode",
        FileFormat::Gltf => "glb",
        FileFormat::Dxf => "dxf",
        FileFormat::ZipPreview => "sc",
        FileFormat::Blend => "blend",
        FileFormat::Compound => "sldprt",
    }
}

/// Renders a thumbnail RGBA image with default options.
pub fn render_thumbnail_from_bytes(
    data: &[u8],
    ext_hint: Option<&str>,
    size: u32,
) -> Result<RgbaImage, String> {
    render_thumbnail_from_bytes_with_resolver(data, ext_hint, size, |fmt| RenderOptions {
        model_color: default_color_for_format(fmt),
        background: BackgroundStyle::LightGradient,
    })
}

/// Renders a thumbnail RGBA image using a caller-supplied options resolver
/// (called after format detection so per-format colors & background apply even on streams).
pub fn render_thumbnail_from_bytes_with_resolver<F>(
    data: &[u8],
    ext_hint: Option<&str>,
    size: u32,
    resolve_opts: F,
) -> Result<RgbaImage, String>
where
    F: FnOnce(FileFormat) -> RenderOptions,
{
    if data.is_empty() || data.len() > MAX_INPUT_BYTES {
        return Err("Input size is empty or exceeds safety limit.".to_string());
    }
    let format = ext_hint
        .and_then(detect_by_extension)
        .unwrap_or_else(|| detect_from_bytes(data));

    let opts = resolve_opts(format);
    let content = load_content(data, format)?;
    Ok(match content {
        ThumbnailContent::Mesh(mesh) => renderer::render_mesh_with_options(&mesh, size, &opts),
        ThumbnailContent::EmbeddedImage(img) => {
            renderer::fit_image_with_bg(&img, size, opts.background)
        }
    })
}

/// Renders a thumbnail RGBA image from a file path on disk (bounded read).
pub fn render_thumbnail_from_path(path: &Path, size: u32) -> Result<RgbaImage, String> {
    render_thumbnail_from_path_with_resolver(path, size, |fmt| RenderOptions {
        model_color: default_color_for_format(fmt),
        background: BackgroundStyle::LightGradient,
    })
}

pub fn render_thumbnail_from_path_with_resolver<F>(
    path: &Path,
    size: u32,
    resolve_opts: F,
) -> Result<RgbaImage, String>
where
    F: FnOnce(FileFormat) -> RenderOptions,
{
    let mut file = File::open(path).map_err(|e| format!("Failed to open file: {e}"))?;
    let meta = file.metadata().map_err(|e| format!("Failed to stat file: {e}"))?;
    if meta.len() == 0 || meta.len() > MAX_INPUT_BYTES as u64 {
        return Err("File is empty or exceeds safety limit.".to_string());
    }
    let mut data = Vec::with_capacity(meta.len() as usize);
    file.by_ref()
        .take((MAX_INPUT_BYTES + 1) as u64)
        .read_to_end(&mut data)
        .map_err(|e| format!("Failed to read file: {e}"))?;
    if data.len() > MAX_INPUT_BYTES {
        return Err("File exceeds safety limit.".to_string());
    }
    let ext = path.extension().and_then(|s| s.to_str());
    render_thumbnail_from_bytes_with_resolver(&data, ext, size, resolve_opts)
}

/// Builds a lightweight sample CAD bracket mesh (with cylindrical boss) for live 3D UI preview.
pub fn build_preview_sample_mesh() -> mesh::MeshData {
    use crate::mesh::{MeshData, Triangle, UpAxis, Vec3};
    let mut tris = Vec::new();
    let mut add_box = |x0: f32, x1: f32, y0: f32, y1: f32, z0: f32, z1: f32| {
        let p = [
            Vec3::new(x0, y0, z0), Vec3::new(x1, y0, z0), Vec3::new(x1, y1, z0), Vec3::new(x0, y1, z0),
            Vec3::new(x0, y0, z1), Vec3::new(x1, y0, z1), Vec3::new(x1, y1, z1), Vec3::new(x0, y1, z1),
        ];
        let faces = [
            (4, 5, 6, 7), (0, 3, 2, 1), (1, 2, 6, 5), (0, 4, 7, 3), (0, 1, 5, 4), (3, 7, 6, 2),
        ];
        for (a, b, c, d) in faces {
            if let Some(t) = Triangle::new(p[a], p[b], p[c]) { tris.push(t); }
            if let Some(t) = Triangle::new(p[a], p[c], p[d]) { tris.push(t); }
        }
    };
    add_box(0.0, 40.0, 0.0, 30.0, 0.0, 12.0);
    add_box(0.0, 12.0, 0.0, 30.0, 12.0, 34.0);

    let segs = 28usize;
    let cx = 26.0f32;
    let cy = 15.0f32;
    let r = 8.5f32;
    let z0 = 12.0f32;
    let z1 = 23.0f32;
    let top_c = Vec3::new(cx, cy, z1);
    for i in 0..segs {
        let a0 = (i as f32 / segs as f32) * std::f32::consts::TAU;
        let a1 = ((i + 1) as f32 / segs as f32) * std::f32::consts::TAU;
        let p00 = Vec3::new(cx + r * a0.cos(), cy + r * a0.sin(), z0);
        let p10 = Vec3::new(cx + r * a1.cos(), cy + r * a1.sin(), z0);
        let p11 = Vec3::new(cx + r * a1.cos(), cy + r * a1.sin(), z1);
        let p01 = Vec3::new(cx + r * a0.cos(), cy + r * a0.sin(), z1);
        if let Some(t) = Triangle::new(p00, p10, p11) { tris.push(t); }
        if let Some(t) = Triangle::new(p00, p11, p01) { tris.push(t); }
        if let Some(t) = Triangle::new(top_c, p01, p11) { tris.push(t); }
    }
    MeshData::new(tris, Vec::new(), UpAxis::ZUp).unwrap()
}

/// Renders the built-in sample CAD bracket mesh to PNG bytes for live settings UI preview.
pub fn render_preview_png(
    size: u32,
    color: [u8; 3],
    bg_style: u32,
    bg_color: [u8; 3],
) -> Vec<u8> {
    let mesh = build_preview_sample_mesh();
    let background = match bg_style {
        1 => BackgroundStyle::White,
        2 => BackgroundStyle::Dark,
        3 => BackgroundStyle::Transparent,
        4 => BackgroundStyle::Custom(bg_color),
        _ => BackgroundStyle::LightGradient,
    };
    let img = renderer::render_mesh_with_options(
        &mesh,
        size.clamp(32, 512),
        &RenderOptions {
            model_color: color,
            background,
        },
    );
    let mut png_bytes = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut png_bytes, img.width, img.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        if let Ok(mut w) = enc.write_header() {
            let _ = w.write_image_data(&img.pixels);
        }
    }
    png_bytes
}

fn load_content(data: &[u8], format: FileFormat) -> Result<ThumbnailContent, String> {
    match format {
        FileFormat::Stl => Ok(ThumbnailContent::Mesh(stl::parse_stl(data)?)),
        FileFormat::ThreeMf => threemf::parse_3mf(data),
        FileFormat::ZipPreview => zip_preview::extract_zip_preview(data)
            .map(ThumbnailContent::EmbeddedImage)
            .or_else(|_| threemf::parse_3mf(data)),
        FileFormat::Step => Ok(ThumbnailContent::Mesh(step::parse_step(data)?)),
        FileFormat::Obj => Ok(ThumbnailContent::Mesh(obj::parse_obj(data)?)),
        FileFormat::Ply => Ok(ThumbnailContent::Mesh(ply::parse_ply(data)?)),
        FileFormat::Amf => Ok(ThumbnailContent::Mesh(amf::parse_amf(data)?)),
        FileFormat::Off => Ok(ThumbnailContent::Mesh(off::parse_off(data)?)),
        FileFormat::GCode => gcode::parse_gcode(data),
        FileFormat::Bgcode => bgcode::parse_bgcode(data),
        FileFormat::Gltf => Ok(ThumbnailContent::Mesh(gltf::parse_gltf(data)?)),
        FileFormat::Blend => {
            blend::extract_blend_thumbnail(data).map(ThumbnailContent::EmbeddedImage)
        }
        FileFormat::Dxf => Ok(ThumbnailContent::Mesh(dxf::parse_dxf(data)?)),
        FileFormat::Compound => compound::extract_compound_preview(data)
            .map(ThumbnailContent::EmbeddedImage)
            .ok_or_else(|| "No embedded preview image found in compound document.".to_string()),
    }
}
