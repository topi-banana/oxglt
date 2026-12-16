//! Small 3D math helpers used by the software-projected world renderer.

use std::ops::{Add, AddAssign, Mul, Neg, Sub};

use oxglt_util::direction::Direction;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

impl Vec3 {
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);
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
        self.dot(self).sqrt()
    }

    pub fn normalized(self) -> Self {
        let len = self.length();
        if len > 1e-8 {
            self * (1.0 / len)
        } else {
            Self::ZERO
        }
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

/// Cardinal direction closest to a unit vector.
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

/// Rotates around the +X axis. +90 maps north (-Z) to up (+Y).
pub fn rotate_x(v: Vec3, degrees: f32) -> Vec3 {
    let (s, c) = degrees.to_radians().sin_cos();
    Vec3::new(v.x, v.y * c - v.z * s, v.y * s + v.z * c)
}

/// Rotates around the +Y axis. +90 maps north (-Z) to east (+X).
pub fn rotate_y(v: Vec3, degrees: f32) -> Vec3 {
    let (s, c) = degrees.to_radians().sin_cos();
    Vec3::new(v.x * c - v.z * s, v.y, v.x * s + v.z * c)
}

/// Rotates around the +Z axis.
pub fn rotate_z(v: Vec3, degrees: f32) -> Vec3 {
    let (s, c) = degrees.to_radians().sin_cos();
    Vec3::new(v.x * c - v.y * s, v.x * s + v.y * c, v.z)
}

/// Block-state model rotation in degrees around X and then Y, around the
/// block center.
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
        let v = rotate_x(v, self.x);
        rotate_y(v, self.y)
    }

    /// Rotates a point in local block coordinates (`0..1`) around the block
    /// center.
    pub fn apply_point(self, p: Vec3) -> Vec3 {
        let center = Vec3::new(0.5, 0.5, 0.5);
        self.apply_dir(p - center) + center
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Camera {
    pub pos: Vec3,
    pub yaw: f32,
    pub pitch: f32,
    pub fov_y: f32,
}

impl Camera {
    pub fn forward(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        Vec3::new(sy * cp, sp, -cy * cp)
    }

    pub fn right(&self) -> Vec3 {
        let (sy, cy) = self.yaw.sin_cos();
        Vec3::new(cy, 0.0, sy)
    }

    pub fn up(&self) -> Vec3 {
        self.right().cross(self.forward())
    }

    /// Camera-space position: x right, y up, z forward.
    pub fn to_view(self, p: Vec3) -> Vec3 {
        let rel = p - self.pos;
        Vec3::new(
            rel.dot(self.right()),
            rel.dot(self.up()),
            rel.dot(self.forward()),
        )
    }

    pub fn forward_direction(&self) -> Direction {
        nearest_direction(self.forward())
    }
}

/// Horizontal direction the camera is looking toward (ignores pitch).
pub fn horizontal_facing(yaw: f32) -> Direction {
    let (s, c) = yaw.sin_cos();
    nearest_horizontal(Vec3::new(s, 0.0, -c))
}

pub fn nearest_horizontal(v: Vec3) -> Direction {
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
