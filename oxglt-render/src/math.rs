//! Small `no_std` 3D math helpers built on `libm`.

use core::ops::{Add, AddAssign, Div, Mul, Neg, Sub};

use oxglt_util::direction::Direction;

/// Fast reciprocal square root using only portable `f32` arithmetic and bit
/// casts, so loops that use it can be auto-vectorized. Three Newton-Raphson
/// iterations recover full `f32` precision for positive normal inputs.
#[inline]
pub fn fast_rsqrt(x: f32) -> f32 {
    let mut y = f32::from_bits(0x5f37_59dfu32.wrapping_sub(x.to_bits() >> 1));
    let half = x * 0.5;
    y = y * (1.5 - half * y * y);
    y = y * (1.5 - half * y * y);
    y = y * (1.5 - half * y * y);
    y
}

/// Two-iteration variant of [`fast_rsqrt`], used where ~1e-5 relative
/// accuracy is sufficient (e.g. cloud shading).
#[inline]
pub fn fast_rsqrt2(x: f32) -> f32 {
    let mut y = f32::from_bits(0x5f37_59dfu32.wrapping_sub(x.to_bits() >> 1));
    let half = x * 0.5;
    y = y * (1.5 - half * y * y);
    y = y * (1.5 - half * y * y);
    y
}

/// Fast `x^(-1/4)` for positive `x` using two Newton iterations on the
/// portable bit-hack seed. Error is below ~2e-4 relative for normal inputs.
#[inline]
pub fn fast_inv_fourth(x: f32) -> f32 {
    let mut y = f32::from_bits(0x4f5c_0012u32.wrapping_sub(x.to_bits() >> 2));
    let q = x * 0.25;
    let y2 = y * y;
    y *= 1.25 - q * y2 * y2;
    let y2 = y * y;
    y *= 1.25 - q * y2 * y2;
    y
}

/// Fast non-negative square root built on [`fast_rsqrt`]. `x` must be `>= 0`.
#[inline]
pub fn fast_sqrt(x: f32) -> f32 {
    x * fast_rsqrt(x)
}

/// Two-iteration variant of [`fast_sqrt`].
#[inline]
pub fn fast_sqrt2(x: f32) -> f32 {
    x * fast_rsqrt2(x)
}

/// `2^t` for `t <= 0` using a vectorizable range reduction and a degree-4
/// polynomial on `[-0.5, 0.5]` (max relative error ~5e-6).
#[inline]
pub fn fast_exp2_nonpos(t: f32) -> f32 {
    // Round to nearest integer with the classic magic-number add. For
    // |t| < 2^22 the low bits of the result encode the integer directly.
    let magic = t + 12_582_912.0;
    let n = (magic.to_bits() as i32) - 0x4b40_0000;
    let f = t - (magic - 12_582_912.0);
    let poly = 1.0 + f * (0.693_121 + f * (0.240_223_5 + f * (0.055_921_976 + f * 0.009_666_369)));
    let exp_bits = ((n + 127).clamp(0, 254) as u32) << 23;
    poly * f32::from_bits(exp_bits)
}

/// `x^exponent` for `x` in `[0, 1]` and `exponent > 0`, accurate to roughly
/// `1e-5` while remaining fully auto-vectorizable (used for gamma).
#[inline]
pub fn fast_pow_unit(x: f32, exponent: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    let bits = x.to_bits();
    let bits_f = bits as f32;
    let t = ((bits & 0x007f_ffff) as f32) * (1.0 / 8_388_608.0);
    // Chebyshev-fit `log2(1 + t) - t` on [0, 1].
    let corr = 3.193_4e-5
        + t * (0.441_267_03
            + t * (-0.705_702_4 + t * (0.408_718_61 + t * (-0.187_720_23 + t * 0.043_428_3))));
    let log2_x = bits_f * (1.0 / 8_388_608.0) + corr - 127.0;
    let t = (log2_x * exponent).max(-126.0);
    let magic = t + 12_582_912.0;
    let exp_bits = magic
        .to_bits()
        .wrapping_add(127u32.wrapping_sub(0x4b40_0000))
        << 23;
    let f = t - (magic - 12_582_912.0);
    // Degree-4 Chebyshev fit of `2^f` on [-0.5, 0.5].
    let poly = 1.0 + f * (0.693_121 + f * (0.240_223_5 + f * (0.055_921_976 + f * 0.009_666_369)));
    poly * f32::from_bits(exp_bits)
}

/// `x^64` by repeated squaring (exactly the mathematical power, avoiding the
/// scalar `powf` call so it can be auto-vectorized).
#[inline]
pub fn pow64(x: f32) -> f32 {
    let x2 = x * x;
    let x4 = x2 * x2;
    let x8 = x4 * x4;
    let x16 = x8 * x8;
    let x32 = x16 * x16;
    x32 * x32
}

pub fn sqrt(x: f32) -> f32 {
    libm::sqrtf(x)
}

pub fn sin_cos(x: f32) -> (f32, f32) {
    (libm::sinf(x), libm::cosf(x))
}

pub fn tan(x: f32) -> f32 {
    libm::tanf(x)
}

pub fn floor(x: f32) -> f32 {
    libm::floorf(x)
}

pub fn ceil(x: f32) -> f32 {
    libm::ceilf(x)
}

pub fn round(x: f32) -> f32 {
    libm::roundf(x)
}

pub fn abs(x: f32) -> f32 {
    libm::fabsf(x)
}

pub fn powf(x: f32, y: f32) -> f32 {
    libm::powf(x, y)
}

pub fn exp(x: f32) -> f32 {
    libm::expf(x)
}

/// Converts degrees to radians without requiring the `f32` std-only method.
pub const fn radians(degrees: f32) -> f32 {
    degrees * (core::f32::consts::PI / 180.0)
}

pub const fn degrees(radians: f32) -> f32 {
    radians * (180.0 / core::f32::consts::PI)
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Self = Self::new(0.0, 0.0);

    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);
    pub const ONE: Self = Self::new(1.0, 1.0, 1.0);
    pub const UP: Self = Self::new(0.0, 1.0, 0.0);

    pub const fn new(x: f32, y: f32, z: f32) -> Self {
        Self { x, y, z }
    }

    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn cross(self, other: Self) -> Self {
        Self::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    pub fn length_squared(self) -> f32 {
        self.dot(self)
    }

    pub fn length(self) -> f32 {
        sqrt(self.dot(self))
    }

    pub fn normalized(self) -> Self {
        let len = self.length();
        if len > 1e-8 {
            self * (1.0 / len)
        } else {
            Self::ZERO
        }
    }

    pub fn min(self, other: Self) -> Self {
        Self::new(
            self.x.min(other.x),
            self.y.min(other.y),
            self.z.min(other.z),
        )
    }

    pub fn max(self, other: Self) -> Self {
        Self::new(
            self.x.max(other.x),
            self.y.max(other.y),
            self.z.max(other.z),
        )
    }

    pub fn lerp(self, other: Self, t: f32) -> Self {
        self + (other - self) * t
    }
}

impl Add for Vec3 {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self::new(self.x + rhs.x, self.y + rhs.y, self.z + rhs.z)
    }
}

impl AddAssign for Vec3 {
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl Sub for Vec3 {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self::new(self.x - rhs.x, self.y - rhs.y, self.z - rhs.z)
    }
}

impl Mul<f32> for Vec3 {
    type Output = Self;
    fn mul(self, rhs: f32) -> Self {
        Self::new(self.x * rhs, self.y * rhs, self.z * rhs)
    }
}

impl Mul<Vec3> for Vec3 {
    type Output = Self;
    fn mul(self, rhs: Vec3) -> Self {
        Self::new(self.x * rhs.x, self.y * rhs.y, self.z * rhs.z)
    }
}

impl Div<f32> for Vec3 {
    type Output = Self;
    fn div(self, rhs: f32) -> Self {
        Self::new(self.x / rhs, self.y / rhs, self.z / rhs)
    }
}

impl Neg for Vec3 {
    type Output = Self;
    fn neg(self) -> Self {
        Self::new(-self.x, -self.y, -self.z)
    }
}

/// Cardinal unit vector for a Minecraft direction (north = -Z).
pub const fn direction_vec(direction: Direction) -> Vec3 {
    match direction {
        Direction::Down => Vec3::new(0.0, -1.0, 0.0),
        Direction::Up => Vec3::new(0.0, 1.0, 0.0),
        Direction::North => Vec3::new(0.0, 0.0, -1.0),
        Direction::South => Vec3::new(0.0, 0.0, 1.0),
        Direction::West => Vec3::new(-1.0, 0.0, 0.0),
        Direction::East => Vec3::new(1.0, 0.0, 0.0),
    }
}

/// Cardinal direction closest to a vector.
pub fn nearest_direction(v: Vec3) -> Direction {
    let mut best = Direction::North;
    let mut best_dot = f32::NEG_INFINITY;
    for dir in Direction::ALL {
        let d = v.dot(direction_vec(dir));
        if d > best_dot {
            best_dot = d;
            best = dir;
        }
    }
    best
}

/// Rotates around the +X axis. +90 degrees maps north (-Z) to up (+Y).
pub fn rotate_x(v: Vec3, degrees: f32) -> Vec3 {
    let (s, c) = sin_cos(radians(degrees));
    Vec3::new(v.x, v.y * c - v.z * s, v.y * s + v.z * c)
}

/// Rotates around the +Y axis. +90 degrees maps north (-Z) to east (+X).
pub fn rotate_y(v: Vec3, degrees: f32) -> Vec3 {
    let (s, c) = sin_cos(radians(degrees));
    Vec3::new(v.x * c - v.z * s, v.y, v.x * s + v.z * c)
}

/// Rotates around the +Z axis.
pub fn rotate_z(v: Vec3, degrees: f32) -> Vec3 {
    let (s, c) = sin_cos(radians(degrees));
    Vec3::new(v.x * c - v.y * s, v.x * s + v.y * c, v.z)
}

/// Block-state model rotation in degrees around X and then Y around the block
/// center.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ModelRotation {
    pub x: f32,
    pub y: f32,
}

impl ModelRotation {
    pub const NONE: Self = Self { x: 0.0, y: 0.0 };

    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    pub fn apply_dir(self, v: Vec3) -> Vec3 {
        rotate_y(rotate_x(v, self.x), self.y)
    }

    pub fn apply_point(self, p: Vec3) -> Vec3 {
        let center = Vec3::new(0.5, 0.5, 0.5);
        self.apply_dir(p - center) + center
    }
}

/// First-person camera.
///
/// Angles are in radians, following the convention used by the demo client:
/// `yaw = 0` looks north (`-Z`), positive yaw turns east (`+X`) and positive
/// pitch looks up. `fov_y` is the vertical field of view in radians.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Camera {
    pub pos: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub fov_y: f32,
}

impl Camera {
    /// Creates a camera from radian angles.
    pub const fn new(pos: Vec3, yaw: f32, pitch: f32, fov_y: f32) -> Self {
        Self {
            pos,
            yaw,
            pitch,
            fov_y,
        }
    }

    /// Creates a camera from degree angles (yaw, pitch, vertical FOV).
    pub fn from_degrees(pos: Vec3, yaw_degrees: f32, pitch_degrees: f32, fov_degrees: f32) -> Self {
        Self {
            pos,
            yaw: radians(yaw_degrees),
            pitch: radians(pitch_degrees),
            fov_y: radians(fov_degrees),
        }
    }

    pub fn forward(&self) -> Vec3 {
        let (sy, cy) = sin_cos(self.yaw);
        let (sp, cp) = sin_cos(self.pitch);
        Vec3::new(sy * cp, sp, -cy * cp)
    }

    pub fn right(&self) -> Vec3 {
        let (sy, cy) = sin_cos(self.yaw);
        Vec3::new(cy, 0.0, sy)
    }

    pub fn up(&self) -> Vec3 {
        self.right().cross(self.forward())
    }

    /// Camera-space position: x right, y up, z forward.
    pub fn to_view(&self, p: Vec3) -> Vec3 {
        let rel = p - self.pos;
        Vec3::new(
            rel.dot(self.right()),
            rel.dot(self.up()),
            rel.dot(self.forward()),
        )
    }
}

impl Default for Camera {
    fn default() -> Self {
        Self::from_degrees(Vec3::new(0.5, 1.62, 0.5), 0.0, 0.0, 70.0)
    }
}

/// Horizontal direction the camera is looking toward (ignores pitch).
pub fn horizontal_facing(yaw: f32) -> Direction {
    let (s, c) = sin_cos(yaw);
    let v = Vec3::new(s, 0.0, -c);
    let mut best = Direction::North;
    let mut best_dot = f32::NEG_INFINITY;
    for dir in Direction::HORIZONTAL {
        let d = v.dot(direction_vec(dir));
        if d > best_dot {
            best_dot = d;
            best = dir;
        }
    }
    best
}
