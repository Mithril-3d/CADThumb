use crate::mesh::{MeshData, RgbaImage, UpAxis, Vec3};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundStyle {
    LightGradient,
    White,
    Dark,
    Transparent,
    Custom([u8; 3]),
}

#[derive(Debug, Clone, Copy)]
pub struct RenderOptions {
    pub model_color: [u8; 3],
    pub background: BackgroundStyle,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            model_color: [58, 148, 204],
            background: BackgroundStyle::LightGradient,
        }
    }
}

pub fn render_mesh(mesh: &MeshData, requested_size: u32) -> RgbaImage {
    render_mesh_with_options(mesh, requested_size, &RenderOptions::default())
}

/// Renders a 3D mesh into an anti-aliased RGBA thumbnail using a true f32 Z-buffer
/// and 2x2 supersampling (SSAA). Supports custom model colors and background styles
/// (including alpha-transparent background).
pub fn render_mesh_with_options(
    mesh: &MeshData,
    requested_size: u32,
    opts: &RenderOptions,
) -> RgbaImage {
    let size = requested_size.clamp(32, 1024) as usize;
    let ss = if size <= 512 { 2usize } else { 1usize };
    let w = size * ss;
    let h = size * ss;

    let mut color_buf = vec![0u8; w * h * 4];
    match opts.background {
        BackgroundStyle::LightGradient => {
            for y in 0..h {
                let t = y as f32 / (h.saturating_sub(1).max(1)) as f32;
                let r = (247.0 - t * 23.0) as u8;
                let g = (250.0 - t * 19.0) as u8;
                let b = (253.0 - t * 14.0) as u8;
                let row = y * w * 4;
                for x in 0..w {
                    let idx = row + x * 4;
                    color_buf[idx] = r;
                    color_buf[idx + 1] = g;
                    color_buf[idx + 2] = b;
                    color_buf[idx + 3] = 255;
                }
            }
        }
        BackgroundStyle::White => {
            for px in color_buf.chunks_exact_mut(4) {
                px.copy_from_slice(&[255, 255, 255, 255]);
            }
        }
        BackgroundStyle::Dark => {
            for y in 0..h {
                let t = y as f32 / (h.saturating_sub(1).max(1)) as f32;
                let r = (42.0 - t * 14.0) as u8;
                let g = (46.0 - t * 14.0) as u8;
                let b = (54.0 - t * 14.0) as u8;
                let row = y * w * 4;
                for x in 0..w {
                    let idx = row + x * 4;
                    color_buf[idx] = r;
                    color_buf[idx + 1] = g;
                    color_buf[idx + 2] = b;
                    color_buf[idx + 3] = 255;
                }
            }
        }
        BackgroundStyle::Transparent => {
            // Already zeroed: [0, 0, 0, 0]
        }
        BackgroundStyle::Custom([r, g, b]) => {
            for px in color_buf.chunks_exact_mut(4) {
                px.copy_from_slice(&[r, g, b, 255]);
            }
        }
    }

    let mut z_buf = vec![f32::NEG_INFINITY; w * h];
    let (cam_right, cam_up, cam_fwd) = build_camera(mesh.up_axis);

    let mut min_x = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    let mut update_bounds = |p: Vec3| {
        let d = p - mesh.center;
        let px = d.dot(cam_right);
        let py = d.dot(cam_up);
        if px < min_x { min_x = px; }
        if px > max_x { max_x = px; }
        if py < min_y { min_y = py; }
        if py > max_y { max_y = py; }
    };
    for t in &mesh.triangles {
        update_bounds(t.a);
        update_bounds(t.b);
        update_bounds(t.c);
    }
    for s in &mesh.segments {
        update_bounds(s.a);
        update_bounds(s.b);
    }

    let span_x = (max_x - min_x).max(1e-5);
    let span_y = (max_y - min_y).max(1e-5);
    let scale = (w as f32 * 0.82) / span_x.max(span_y);
    let mid_x = (min_x + max_x) * 0.5;
    let mid_y = (min_y + max_y) * 0.5;
    let cx = w as f32 * 0.5;
    let cy = h as f32 * 0.5;

    let key_dir = Vec3::new(-0.42, 0.58, 0.70).normalize_or(Vec3::Z);
    let fill_dir = Vec3::new(0.75, -0.15, 0.64).normalize_or(Vec3::Z);
    let rim_dir = Vec3::new(0.15, -0.75, -0.64).normalize_or(Vec3::Z);
    let view_dir = Vec3::Z;
    let half_vec = (key_dir + view_dir).normalize_or(Vec3::Z);

    let base_r = opts.model_color[0] as f32;
    let base_g = opts.model_color[1] as f32;
    let base_b = opts.model_color[2] as f32;

    for tri in &mesh.triangles {
        let da = tri.a - mesh.center;
        let db = tri.b - mesh.center;
        let dc = tri.c - mesh.center;

        let ax = cx + (da.dot(cam_right) - mid_x) * scale;
        let ay = cy - (da.dot(cam_up) - mid_y) * scale;
        let az = da.dot(cam_fwd);

        let bx = cx + (db.dot(cam_right) - mid_x) * scale;
        let by = cy - (db.dot(cam_up) - mid_y) * scale;
        let bz = db.dot(cam_fwd);

        let cx_p = cx + (dc.dot(cam_right) - mid_x) * scale;
        let cy_p = cy - (dc.dot(cam_up) - mid_y) * scale;
        let cz = dc.dot(cam_fwd);

        let mut n = Vec3::new(
            tri.normal.dot(cam_right),
            tri.normal.dot(cam_up),
            tri.normal.dot(cam_fwd),
        )
        .normalize_or(Vec3::Z);
        if n.z < 0.0 {
            n = -n;
        }

        let ndl_key = n.dot(key_dir).max(0.0);
        let ndl_fill = n.dot(fill_dir).max(0.0);
        let ndl_rim = n.dot(rim_dir).max(0.0);
        let spec = n.dot(half_vec).max(0.0).powi(24) * 0.28;

        let hemi = 0.24 + 0.08 * (n.y * 0.5 + 0.5);
        let diffuse = hemi + ndl_key * 0.68 + ndl_fill * 0.22;
        let rim = ndl_rim * 0.14;

        let r = (base_r * diffuse + rim * 210.0 + spec * 255.0).clamp(0.0, 255.0) as u8;
        let g = (base_g * diffuse + rim * 220.0 + spec * 255.0).clamp(0.0, 255.0) as u8;
        let b = (base_b * diffuse + rim * 235.0 + spec * 255.0).clamp(0.0, 255.0) as u8;

        rasterize_triangle(
            &mut color_buf,
            &mut z_buf,
            w,
            h,
            (ax, ay, az),
            (bx, by, bz),
            (cx_p, cy_p, cz),
            [r, g, b],
        );
    }

    if !mesh.segments.is_empty() {
        let thickness = (w as f32 / 240.0).max(1.0) as i32;
        let wire_color = if mesh.triangles.is_empty() {
            opts.model_color
        } else {
            [
                (opts.model_color[0] as u16 * 55 / 100) as u8,
                (opts.model_color[1] as u16 * 55 / 100) as u8,
                (opts.model_color[2] as u16 * 55 / 100) as u8,
            ]
        };
        let z_bias = (span_x.max(span_y)) * 0.002;
        for seg in &mesh.segments {
            let da = seg.a - mesh.center;
            let db = seg.b - mesh.center;
            let ax = cx + (da.dot(cam_right) - mid_x) * scale;
            let ay = cy - (da.dot(cam_up) - mid_y) * scale;
            let az = da.dot(cam_fwd) + z_bias;
            let bx = cx + (db.dot(cam_right) - mid_x) * scale;
            let by = cy - (db.dot(cam_up) - mid_y) * scale;
            let bz = db.dot(cam_fwd) + z_bias;
            rasterize_line(
                &mut color_buf,
                &mut z_buf,
                w,
                h,
                (ax, ay, az),
                (bx, by, bz),
                thickness,
                wire_color,
            );
        }
    }

    if ss == 1 {
        RgbaImage {
            width: size as u32,
            height: size as u32,
            pixels: color_buf,
        }
    } else {
        downsample_2x2(&color_buf, size)
    }
}

fn build_camera(up_axis: UpAxis) -> (Vec3, Vec3, Vec3) {
    let (eye, world_up) = match up_axis {
        UpAxis::ZUp => (Vec3::new(1.0, -1.25, 0.85), Vec3::Z),
        UpAxis::YUp => (Vec3::new(1.0, 0.85, 1.25), Vec3::Y),
    };
    let cam_fwd = eye.normalize_or(Vec3::Z);
    let cam_right = world_up.cross(cam_fwd).normalize_or(Vec3::X);
    let cam_up = cam_fwd.cross(cam_right).normalize_or(Vec3::Y);
    (cam_right, cam_up, cam_fwd)
}

#[inline]
fn edge_fn(ax: f32, ay: f32, bx: f32, by: f32, px: f32, py: f32) -> f32 {
    (px - ax) * (by - ay) - (py - ay) * (bx - ax)
}

#[allow(clippy::too_many_arguments)]
fn rasterize_triangle(
    color_buf: &mut [u8],
    z_buf: &mut [f32],
    w: usize,
    h: usize,
    v0: (f32, f32, f32),
    v1: (f32, f32, f32),
    v2: (f32, f32, f32),
    rgb: [u8; 3],
) {
    let mut area = edge_fn(v0.0, v0.1, v1.0, v1.1, v2.0, v2.1);
    if area.abs() < 1e-4 {
        return;
    }
    let (p0, p1, p2) = if area < 0.0 {
        area = -area;
        (v0, v2, v1)
    } else {
        (v0, v1, v2)
    };
    let inv_area = 1.0 / area;

    let min_x = p0.0.min(p1.0).min(p2.0).floor().max(0.0) as usize;
    let max_x = p0.0.max(p1.0).max(p2.0).ceil().min((w - 1) as f32) as usize;
    let min_y = p0.1.min(p1.1).min(p2.1).floor().max(0.0) as usize;
    let max_y = p0.1.max(p1.1).max(p2.1).ceil().min((h - 1) as f32) as usize;

    if min_x > max_x || min_y > max_y {
        return;
    }

    let dx0 = p2.1 - p1.1;
    let dy0 = p1.0 - p2.0;
    let dx1 = p0.1 - p2.1;
    let dy1 = p2.0 - p0.0;
    let dx2 = p1.1 - p0.1;
    let dy2 = p0.0 - p1.0;

    let start_x = min_x as f32 + 0.5;
    let start_y = min_y as f32 + 0.5;
    let mut w0_row = edge_fn(p1.0, p1.1, p2.0, p2.1, start_x, start_y);
    let mut w1_row = edge_fn(p2.0, p2.1, p0.0, p0.1, start_x, start_y);
    let mut w2_row = edge_fn(p0.0, p0.1, p1.0, p1.1, start_x, start_y);

    for y in min_y..=max_y {
        let mut w0 = w0_row;
        let mut w1 = w1_row;
        let mut w2 = w2_row;
        let row_idx = y * w;
        for x in min_x..=max_x {
            if w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0 {
                let z = (w0 * p0.2 + w1 * p1.2 + w2 * p2.2) * inv_area;
                let idx = row_idx + x;
                if z > z_buf[idx] {
                    z_buf[idx] = z;
                    let c = idx * 4;
                    color_buf[c] = rgb[0];
                    color_buf[c + 1] = rgb[1];
                    color_buf[c + 2] = rgb[2];
                    color_buf[c + 3] = 255;
                }
            }
            w0 += dx0;
            w1 += dx1;
            w2 += dx2;
        }
        w0_row += dy0;
        w1_row += dy1;
        w2_row += dy2;
    }
}

#[allow(clippy::too_many_arguments)]
fn rasterize_line(
    color_buf: &mut [u8],
    z_buf: &mut [f32],
    w: usize,
    h: usize,
    a: (f32, f32, f32),
    b: (f32, f32, f32),
    radius: i32,
    rgb: [u8; 3],
) {
    let dx = b.0 - a.0;
    let dy = b.1 - a.1;
    let steps = dx.abs().max(dy.abs()).ceil() as i32;
    if steps <= 0 {
        return;
    }
    let inv = 1.0 / steps as f32;
    let r_sq = radius * radius;
    for i in 0..=steps {
        let t = i as f32 * inv;
        let px = (a.0 + dx * t).round() as i32;
        let py = (a.1 + dy * t).round() as i32;
        let pz = a.2 + (b.2 - a.2) * t;
        for oy in -radius..=radius {
            let y = py + oy;
            if y < 0 || y >= h as i32 {
                continue;
            }
            for ox in -radius..=radius {
                if ox * ox + oy * oy > r_sq {
                    continue;
                }
                let x = px + ox;
                if x < 0 || x >= w as i32 {
                    continue;
                }
                let idx = (y as usize) * w + (x as usize);
                if pz >= z_buf[idx] {
                    z_buf[idx] = pz;
                    let c = idx * 4;
                    color_buf[c] = rgb[0];
                    color_buf[c + 1] = rgb[1];
                    color_buf[c + 2] = rgb[2];
                    color_buf[c + 3] = 255;
                }
            }
        }
    }
}

/// Alpha-aware 2x2 box filter downsampling (produces clean anti-aliased edges
/// for both opaque and transparent backgrounds).
fn downsample_2x2(src: &[u8], dst_size: usize) -> RgbaImage {
    let src_w = dst_size * 2;
    let mut dst = RgbaImage::new(dst_size as u32, dst_size as u32);
    for y in 0..dst_size {
        let sy0 = (y * 2) * src_w * 4;
        let sy1 = (y * 2 + 1) * src_w * 4;
        let dy = y * dst_size * 4;
        for x in 0..dst_size {
            let sx = x * 8;
            let p00 = sy0 + sx;
            let p10 = p00 + 4;
            let p01 = sy1 + sx;
            let p11 = p01 + 4;
            let d = dy + x * 4;

            let a00 = src[p00 + 3] as u32;
            let a10 = src[p10 + 3] as u32;
            let a01 = src[p01 + 3] as u32;
            let a11 = src[p11 + 3] as u32;
            let a_sum = a00 + a10 + a01 + a11;

            if a_sum == 0 {
                dst.pixels[d..d + 4].copy_from_slice(&[0, 0, 0, 0]);
            } else if a_sum == 1020 {
                for ch in 0..3 {
                    let sum = src[p00 + ch] as u32
                        + src[p10 + ch] as u32
                        + src[p01 + ch] as u32
                        + src[p11 + ch] as u32;
                    dst.pixels[d + ch] = ((sum + 2) >> 2) as u8;
                }
                dst.pixels[d + 3] = 255;
            } else {
                // Coverage-weighted RGB average for crisp transparent edges
                for ch in 0..3 {
                    let num = src[p00 + ch] as u32 * a00
                        + src[p10 + ch] as u32 * a10
                        + src[p01 + ch] as u32 * a01
                        + src[p11 + ch] as u32 * a11;
                    dst.pixels[d + ch] = ((num + a_sum / 2) / a_sum).min(255) as u8;
                }
                dst.pixels[d + 3] = ((a_sum + 2) >> 2) as u8;
            }
        }
    }
    dst
}

/// Fits an embedded RGBA image into a square thumbnail with bilinear resampling.
pub fn fit_image(src: &RgbaImage, requested_size: u32) -> RgbaImage {
    fit_image_with_bg(src, requested_size, BackgroundStyle::White)
}

pub fn fit_image_with_bg(
    src: &RgbaImage,
    requested_size: u32,
    bg: BackgroundStyle,
) -> RgbaImage {
    let size = requested_size.clamp(32, 1024);
    let mut dst = RgbaImage::new(size, size);
    let (bg_rgb, transparent_bg) = match bg {
        BackgroundStyle::Transparent => ([0u8, 0, 0], true),
        BackgroundStyle::Dark => ([36u8, 40, 48], false),
        BackgroundStyle::Custom(c) => (c, false),
        BackgroundStyle::White | BackgroundStyle::LightGradient => ([255u8, 255, 255], false),
    };
    if !transparent_bg {
        for px in dst.pixels.chunks_exact_mut(4) {
            px.copy_from_slice(&[bg_rgb[0], bg_rgb[1], bg_rgb[2], 255]);
        }
    }
    if src.width == 0 || src.height == 0 {
        return dst;
    }

    let scale = (size as f32 / src.width as f32).min(size as f32 / src.height as f32);
    let target_w = ((src.width as f32 * scale).round() as u32).clamp(1, size);
    let target_h = ((src.height as f32 * scale).round() as u32).clamp(1, size);
    let off_x = (size - target_w) / 2;
    let off_y = (size - target_h) / 2;

    for y in 0..target_h {
        let sy = (y as f32 + 0.5) * (src.height as f32 / target_h as f32) - 0.5;
        let y0 = sy.floor().clamp(0.0, (src.height - 1) as f32) as u32;
        let y1 = (y0 + 1).min(src.height - 1);
        let fy = (sy - y0 as f32).clamp(0.0, 1.0);

        for x in 0..target_w {
            let sx = (x as f32 + 0.5) * (src.width as f32 / target_w as f32) - 0.5;
            let x0 = sx.floor().clamp(0.0, (src.width - 1) as f32) as u32;
            let x1 = (x0 + 1).min(src.width - 1);
            let fx = (sx - x0 as f32).clamp(0.0, 1.0);

            let sample = |px: u32, py: u32| -> [f32; 4] {
                let i = ((py * src.width + px) * 4) as usize;
                [
                    src.pixels[i] as f32,
                    src.pixels[i + 1] as f32,
                    src.pixels[i + 2] as f32,
                    src.pixels[i + 3] as f32,
                ]
            };
            let c00 = sample(x0, y0);
            let c10 = sample(x1, y0);
            let c01 = sample(x0, y1);
            let c11 = sample(x1, y1);

            let mut out = [0.0f32; 4];
            for ch in 0..4 {
                let top = c00[ch] + (c10[ch] - c00[ch]) * fx;
                let bot = c01[ch] + (c11[ch] - c01[ch]) * fx;
                out[ch] = top + (bot - top) * fy;
            }
            let di = (((off_y + y) * size + (off_x + x)) * 4) as usize;
            if transparent_bg {
                dst.pixels[di] = out[0].clamp(0.0, 255.0) as u8;
                dst.pixels[di + 1] = out[1].clamp(0.0, 255.0) as u8;
                dst.pixels[di + 2] = out[2].clamp(0.0, 255.0) as u8;
                dst.pixels[di + 3] = out[3].clamp(0.0, 255.0) as u8;
            } else {
                let alpha = (out[3] / 255.0).clamp(0.0, 1.0);
                let inv_a = 1.0 - alpha;
                dst.pixels[di] = (out[0] * alpha + bg_rgb[0] as f32 * inv_a).clamp(0.0, 255.0) as u8;
                dst.pixels[di + 1] =
                    (out[1] * alpha + bg_rgb[1] as f32 * inv_a).clamp(0.0, 255.0) as u8;
                dst.pixels[di + 2] =
                    (out[2] * alpha + bg_rgb[2] as f32 * inv_a).clamp(0.0, 255.0) as u8;
                dst.pixels[di + 3] = 255;
            }
        }
    }
    dst
}
