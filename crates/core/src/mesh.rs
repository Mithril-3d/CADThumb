use std::ops::{Add, Mul, Neg, Sub};

pub const MAX_TRIANGLES: usize = 3_000_000;
pub const MAX_SEGMENTS: usize = 500_000;
pub const MAX_INPUT_BYTES: usize = 256 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0, z: 0.0 };
    pub const X: Self = Self { x: 1.0, y: 0.0, z: 0.0 };
    pub const Y: Self = Self { x: 0.0, y: 1.0, z: 0.0 };
    pub const Z: Self = Self { x: 0.0, y: 0.0, z: 1.0 };

    #[inline]
    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    #[inline]
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    #[inline]
    pub fn dot(self, rhs: Self) -> f32 {
        self.x * rhs.x + self.y * rhs.y + self.z * rhs.z
    }

    #[inline]
    pub fn cross(self, rhs: Self) -> Self {
        Self {
            x: self.y * rhs.z - self.z * rhs.y,
            y: self.z * rhs.x - self.x * rhs.z,
            z: self.x * rhs.y - self.y * rhs.x,
        }
    }

    #[inline]
    pub fn length_sq(self) -> f32 {
        self.dot(self)
    }

    #[inline]
    pub fn length(self) -> f32 {
        self.length_sq().sqrt()
    }

    #[inline]
    pub fn normalize_or(self, fallback: Self) -> Self {
        let len_sq = self.length_sq();
        if len_sq > 1e-12 && len_sq.is_finite() {
            let inv = 1.0 / len_sq.sqrt();
            Self::new(self.x * inv, self.y * inv, self.z * inv)
        } else {
            fallback
        }
    }

    #[inline]
    pub fn min(self, rhs: Self) -> Self {
        Self::new(self.x.min(rhs.x), self.y.min(rhs.y), self.z.min(rhs.z))
    }

    #[inline]
    pub fn max(self, rhs: Self) -> Self {
        Self::new(self.x.max(rhs.x), self.y.max(rhs.y), self.z.max(rhs.z))
    }

    #[inline]
    pub fn lerp(self, rhs: Self, t: f32) -> Self {
        Self::new(
            self.x + (rhs.x - self.x) * t,
            self.y + (rhs.y - self.y) * t,
            self.z + (rhs.z - self.z) * t,
        )
    }
}

impl Add for Vec3 {
    type Output = Self;
    #[inline]
    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y, self.z + rhs.z)
    }
}

impl Sub for Vec3 {
    type Output = Self;
    #[inline]
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y, self.z - rhs.z)
    }
}

impl Mul<f32> for Vec3 {
    type Output = Self;
    #[inline]
    fn mul(self, rhs: f32) -> Self {
        Self::new(self.x * rhs, self.y * rhs, self.z * rhs)
    }
}

impl Neg for Vec3 {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y, -self.z)
    }
}

/// 4x4 affine / rigid transform matrix in column-major order (`m[col][row]`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mat4 {
    pub m: [[f32; 4]; 4],
}

impl Mat4 {
    pub const IDENTITY: Self = Self {
        m: [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ],
    };

    pub fn from_basis_origin(x: Vec3, y: Vec3, z: Vec3, origin: Vec3) -> Self {
        Self {
            m: [
                [x.x, x.y, x.z, 0.0],
                [y.x, y.y, y.z, 0.0],
                [z.x, z.y, z.z, 0.0],
                [origin.x, origin.y, origin.z, 1.0],
            ],
        }
    }

    /// 3MF 12-float row-vector transform:
    /// `m00 m01 m02 m10 m11 m12 m20 m21 m22 m30 m31 m32`
    /// where `v' = [vx vy vz 1] * M`.
    pub fn from_3mf_12(n: &[f32; 12]) -> Self {
        Self {
            m: [
                [n[0], n[1], n[2], 0.0],
                [n[3], n[4], n[5], 0.0],
                [n[6], n[7], n[8], 0.0],
                [n[9], n[10], n[11], 1.0],
            ],
        }
    }

    /// Inverse of a rigid/orthonormal transform `[R t; 0 1]`.
    pub fn inverse_rigid(self) -> Self {
        let rx = Vec3::new(self.m[0][0], self.m[0][1], self.m[0][2]);
        let ry = Vec3::new(self.m[1][0], self.m[1][1], self.m[1][2]);
        let rz = Vec3::new(self.m[2][0], self.m[2][1], self.m[2][2]);
        let t = Vec3::new(self.m[3][0], self.m[3][1], self.m[3][2]);
        let ix = Vec3::new(rx.x, ry.x, rz.x);
        let iy = Vec3::new(rx.y, ry.y, rz.y);
        let iz = Vec3::new(rx.z, ry.z, rz.z);
        let it = Vec3::new(-rx.dot(t), -ry.dot(t), -rz.dot(t));
        Self::from_basis_origin(ix, iy, iz, it)
    }

    #[inline]
    pub fn mul_mat(self, rhs: Self) -> Self {
        let mut out = [[0.0f32; 4]; 4];
        for c in 0..4 {
            for r in 0..4 {
                out[c][r] = self.m[0][r] * rhs.m[c][0]
                    + self.m[1][r] * rhs.m[c][1]
                    + self.m[2][r] * rhs.m[c][2]
                    + self.m[3][r] * rhs.m[c][3];
            }
        }
        Self { m: out }
    }

    #[inline]
    pub fn transform_point(self, p: Vec3) -> Vec3 {
        Vec3::new(
            self.m[0][0] * p.x + self.m[1][0] * p.y + self.m[2][0] * p.z + self.m[3][0],
            self.m[0][1] * p.x + self.m[1][1] * p.y + self.m[2][1] * p.z + self.m[3][1],
            self.m[0][2] * p.x + self.m[1][2] * p.y + self.m[2][2] * p.z + self.m[3][2],
        )
    }

    #[inline]
    pub fn transform_dir(self, d: Vec3) -> Vec3 {
        Vec3::new(
            self.m[0][0] * d.x + self.m[1][0] * d.y + self.m[2][0] * d.z,
            self.m[0][1] * d.x + self.m[1][1] * d.y + self.m[2][1] * d.z,
            self.m[0][2] * d.x + self.m[1][2] * d.y + self.m[2][2] * d.z,
        )
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Triangle {
    pub a: Vec3,
    pub b: Vec3,
    pub c: Vec3,
    pub normal: Vec3,
}

impl Triangle {
    #[inline]
    pub fn new(a: Vec3, b: Vec3, c: Vec3) -> Option<Self> {
        if !a.is_finite() || !b.is_finite() || !c.is_finite() {
            return None;
        }
        let cross = (b - a).cross(c - a);
        let len_sq = cross.length_sq();
        if !len_sq.is_finite() || len_sq <= 1e-20 {
            return None;
        }
        let normal = cross * (1.0 / len_sq.sqrt());
        Some(Self { a, b, c, normal })
    }

    #[inline]
    pub fn with_normal(a: Vec3, b: Vec3, c: Vec3, supplied_normal: Vec3) -> Option<Self> {
        if !a.is_finite() || !b.is_finite() || !c.is_finite() {
            return None;
        }
        let cross = (b - a).cross(c - a);
        let cross_len_sq = cross.length_sq();
        if !cross_len_sq.is_finite() || cross_len_sq <= 1e-20 {
            return None;
        }
        let geo_normal = cross * (1.0 / cross_len_sq.sqrt());
        // Prefer geometric normal if supplied normal is degenerate or NaN,
        // otherwise keep supplied normal aligned with geometric normal.
        let normal = if supplied_normal.is_finite() && supplied_normal.length_sq() > 1e-8 {
            let n = supplied_normal.normalize_or(geo_normal);
            if n.dot(geo_normal) < 0.0 {
                -n
            } else {
                n
            }
        } else {
            geo_normal
        };
        Some(Self { a, b, c, normal })
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LineSegment {
    pub a: Vec3,
    pub b: Vec3,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpAxis {
    ZUp,
    YUp,
}

#[derive(Debug, Clone)]
pub struct MeshData {
    pub triangles: Vec<Triangle>,
    pub segments: Vec<LineSegment>,
    pub min: Vec3,
    pub max: Vec3,
    pub center: Vec3,
    pub up_axis: UpAxis,
}

impl MeshData {
    pub fn new(triangles: Vec<Triangle>, segments: Vec<LineSegment>, up_axis: UpAxis) -> Result<Self, String> {
        if triangles.is_empty() && segments.is_empty() {
            return Err("Model contains no renderable geometry.".to_string());
        }
        let mut min = Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY);
        let mut max = Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);

        for t in &triangles {
            min = min.min(t.a).min(t.b).min(t.c);
            max = max.max(t.a).max(t.b).max(t.c);
        }
        for s in &segments {
            min = min.min(s.a).min(s.b);
            max = max.max(s.a).max(s.b);
        }
        if !min.is_finite() || !max.is_finite() {
            return Err("Model bounds are invalid.".to_string());
        }
        let center = (min + max) * 0.5;
        Ok(Self {
            triangles,
            segments,
            min,
            max,
            center,
            up_axis,
        })
    }
}

#[derive(Debug, Clone)]
pub struct RgbaImage {
    pub width: u32,
    pub height: u32,
    /// Tightly packed RGBA8888 pixels (width * height * 4 bytes).
    pub pixels: Vec<u8>,
}

impl RgbaImage {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pixels: vec![0u8; (width as usize) * (height as usize) * 4],
        }
    }
}

pub enum ThumbnailContent {
    Mesh(MeshData),
    EmbeddedImage(RgbaImage),
}

pub fn add_polygon_fan(out: &mut Vec<Triangle>, vertices: &[Vec3], indices: &[usize]) {
    if indices.len() < 3 {
        return;
    }
    let v0 = match vertices.get(indices[0]) {
        Some(&v) => v,
        None => return,
    };
    for i in 1..(indices.len() - 1) {
        if out.len() >= MAX_TRIANGLES {
            return;
        }
        let (Some(&v1), Some(&v2)) = (vertices.get(indices[i]), vertices.get(indices[i + 1])) else {
            continue;
        };
        if let Some(tri) = Triangle::new(v0, v1, v2) {
            out.push(tri);
        }
    }
}
