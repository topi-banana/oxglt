//! Double-precision world-space math types mirroring Minecraft's
//! `net.minecraft.world.phys.Vec3` and `net.minecraft.world.phys.AABB`.

use crate::{
    direction::{Axis, Direction},
    pos::BlockPos,
};

/// `Vec3`: a mutable-free triple of doubles used for entity positions,
/// movement and geometry. Minecraft keeps the components public and final;
/// here they are public fields with `x()`/`y()`/`z()` accessors as well.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub const ZERO: Self = Self::new(0.0, 0.0, 0.0);
    pub const X_AXIS: Self = Self::new(1.0, 0.0, 0.0);
    pub const Y_AXIS: Self = Self::new(0.0, 1.0, 0.0);
    pub const Z_AXIS: Self = Self::new(0.0, 0.0, 1.0);

    pub const fn new(x: f64, y: f64, z: f64) -> Self {
        Self { x, y, z }
    }

    /// `Vec3.atLowerCornerOf(Vec3i)`.
    pub const fn at_lower_corner_of(pos: BlockPos) -> Self {
        Self::new(pos.x() as f64, pos.y() as f64, pos.z() as f64)
    }

    /// `Vec3.atLowerCornerWithOffset(Vec3i, double, double, double)`.
    pub const fn at_lower_corner_with_offset(pos: BlockPos, x: f64, y: f64, z: f64) -> Self {
        Self::new(pos.x() as f64 + x, pos.y() as f64 + y, pos.z() as f64 + z)
    }

    /// `Vec3.atCenterOf(Vec3i)`.
    pub const fn at_center_of(pos: BlockPos) -> Self {
        Self::at_lower_corner_with_offset(pos, 0.5, 0.5, 0.5)
    }

    /// `Vec3.atCenterOfWithY(Vec3i, double)`.
    pub const fn at_center_of_with_y(pos: BlockPos, y: f64) -> Self {
        Self::new(pos.x() as f64 + 0.5, y, pos.z() as f64 + 0.5)
    }

    /// `Vec3.atBottomCenterOf(Vec3i)`.
    pub const fn at_bottom_center_of(pos: BlockPos) -> Self {
        Self::at_lower_corner_with_offset(pos, 0.5, 0.0, 0.5)
    }

    /// `Vec3.upFromBottomCenterOf(Vec3i, double)`.
    pub const fn up_from_bottom_center_of(pos: BlockPos, y_offset: f64) -> Self {
        Self::at_lower_corner_with_offset(pos, 0.5, y_offset, 0.5)
    }

    pub const fn x(self) -> f64 {
        self.x
    }

    pub const fn y(self) -> f64 {
        self.y
    }

    pub const fn z(self) -> f64 {
        self.z
    }

    /// `Vec3#vectorTo`: the vector from `self` to `other`.
    pub fn vector_to(self, other: Self) -> Self {
        other.subtract(self)
    }

    /// `Vec3#normalize`, including its length threshold of `1.0E-5F`.
    pub fn normalize(self) -> Self {
        let dist = libm::sqrt(self.x * self.x + self.y * self.y + self.z * self.z);
        if dist < 1.0e-5_f32 as f64 {
            Self::ZERO
        } else {
            Self::new(self.x / dist, self.y / dist, self.z / dist)
        }
    }

    /// Alias for [`Vec3::normalize`], matching the renderer's spelling.
    pub fn normalized(self) -> Self {
        self.normalize()
    }

    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    pub fn cross(self, other: Self) -> Self {
        Self::new(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    #[allow(clippy::should_implement_trait)]
    pub fn add(self, other: Self) -> Self {
        Self::new(self.x + other.x, self.y + other.y, self.z + other.z)
    }

    pub fn add_xyz(self, x: f64, y: f64, z: f64) -> Self {
        Self::new(self.x + x, self.y + y, self.z + z)
    }

    pub fn add_scalar(self, value: f64) -> Self {
        self.add_xyz(value, value, value)
    }

    pub fn subtract(self, other: Self) -> Self {
        Self::new(self.x - other.x, self.y - other.y, self.z - other.z)
    }

    pub fn subtract_xyz(self, x: f64, y: f64, z: f64) -> Self {
        Self::new(self.x - x, self.y - y, self.z - z)
    }

    pub fn subtract_scalar(self, value: f64) -> Self {
        self.subtract_xyz(value, value, value)
    }

    pub fn scale(self, scale: f64) -> Self {
        Self::new(self.x * scale, self.y * scale, self.z * scale)
    }

    pub fn reverse(self) -> Self {
        self.scale(-1.0)
    }

    pub fn multiply(self, scale: Self) -> Self {
        self.multiply_xyz(scale.x, scale.y, scale.z)
    }

    pub fn multiply_xyz(self, x_scale: f64, y_scale: f64, z_scale: f64) -> Self {
        Self::new(self.x * x_scale, self.y * y_scale, self.z * z_scale)
    }

    pub fn horizontal(self) -> Self {
        Self::new(self.x, 0.0, self.z)
    }

    pub fn length(self) -> f64 {
        libm::sqrt(self.x * self.x + self.y * self.y + self.z * self.z)
    }

    pub fn length_sqr(self) -> f64 {
        self.x * self.x + self.y * self.y + self.z * self.z
    }

    /// Alias matching the renderer's spelling.
    pub fn length_squared(self) -> f64 {
        self.length_sqr()
    }

    pub fn horizontal_distance(self) -> f64 {
        libm::sqrt(self.x * self.x + self.z * self.z)
    }

    pub fn horizontal_distance_sqr(self) -> f64 {
        self.x * self.x + self.z * self.z
    }

    pub fn distance_to(self, other: Self) -> f64 {
        libm::sqrt(self.distance_to_sqr(other))
    }

    pub fn distance_to_sqr(self, other: Self) -> f64 {
        let xd = other.x - self.x;
        let yd = other.y - self.y;
        let zd = other.z - self.z;
        xd * xd + yd * yd + zd * zd
    }

    pub fn distance_to_sqr_xyz(self, x: f64, y: f64, z: f64) -> f64 {
        let xd = x - self.x;
        let yd = y - self.y;
        let zd = z - self.z;
        xd * xd + yd * yd + zd * zd
    }

    pub fn closer_than(self, other: Self, distance: f64) -> bool {
        self.distance_to_sqr(other) < distance * distance
    }

    pub fn closer_than_xyz(self, x: f64, y: f64, z: f64, distance: f64) -> bool {
        self.distance_to_sqr_xyz(x, y, z) < distance * distance
    }

    pub fn closer_than_xz_y(self, other: Self, distance_xz: f64, distance_y: f64) -> bool {
        let dx = other.x - self.x;
        let dy = other.y - self.y;
        let dz = other.z - self.z;
        (dx * dx + dz * dz) < distance_xz * distance_xz && dy.abs() < distance_y
    }

    pub fn lerp(self, other: Self, alpha: f64) -> Self {
        Self::new(
            lerp(alpha, self.x, other.x),
            lerp(alpha, self.y, other.y),
            lerp(alpha, self.z, other.z),
        )
    }

    pub fn with(self, axis: Axis, value: f64) -> Self {
        match axis {
            Axis::X => Self::new(value, self.y, self.z),
            Axis::Y => Self::new(self.x, value, self.z),
            Axis::Z => Self::new(self.x, self.y, value),
        }
    }

    pub fn get(self, axis: Axis) -> f64 {
        match axis {
            Axis::X => self.x,
            Axis::Y => self.y,
            Axis::Z => self.z,
        }
    }

    pub fn relative(self, direction: Direction, distance: f64) -> Self {
        let (dx, dy, dz) = direction.normal();
        Self::new(
            self.x + distance * dx as f64,
            self.y + distance * dy as f64,
            self.z + distance * dz as f64,
        )
    }

    pub fn rotate_clockwise_90(self) -> Self {
        Self::new(-self.z, self.y, self.x)
    }

    pub fn projected_on(self, onto: Self) -> Self {
        if onto.length_sqr() == 0.0 {
            onto
        } else {
            onto.scale(self.dot(onto)).scale(1.0 / onto.length_sqr())
        }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }
}

impl core::fmt::Display for Vec3 {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "({}, {}, {})", self.x, self.y, self.z)
    }
}

impl core::ops::Add for Vec3 {
    type Output = Self;

    fn add(self, rhs: Self) -> Self::Output {
        Vec3::new(self.x + rhs.x, self.y + rhs.y, self.z + rhs.z)
    }
}

impl core::ops::AddAssign for Vec3 {
    fn add_assign(&mut self, rhs: Self) {
        *self = *self + rhs;
    }
}

impl core::ops::Sub for Vec3 {
    type Output = Self;

    fn sub(self, rhs: Self) -> Self::Output {
        Vec3::new(self.x - rhs.x, self.y - rhs.y, self.z - rhs.z)
    }
}

impl core::ops::SubAssign for Vec3 {
    fn sub_assign(&mut self, rhs: Self) {
        *self = *self - rhs;
    }
}

impl core::ops::Mul<f64> for Vec3 {
    type Output = Self;

    fn mul(self, rhs: f64) -> Self::Output {
        Vec3::new(self.x * rhs, self.y * rhs, self.z * rhs)
    }
}

impl core::ops::Div<f64> for Vec3 {
    type Output = Self;

    fn div(self, rhs: f64) -> Self::Output {
        Vec3::new(self.x / rhs, self.y / rhs, self.z / rhs)
    }
}

impl core::ops::Neg for Vec3 {
    type Output = Self;

    fn neg(self) -> Self::Output {
        Vec3::new(-self.x, -self.y, -self.z)
    }
}

/// `Mth.floor(double)` followed by Java's saturating `(int)` cast.
pub fn floor_i32(value: f64) -> i32 {
    let truncated = value as i32;
    if value < truncated as f64 {
        truncated.saturating_sub(1)
    } else {
        truncated
    }
}

fn lerp(alpha: f64, p0: f64, p1: f64) -> f64 {
    p0 + alpha * (p1 - p0)
}

/// `net.minecraft.world.phys.AABB` (axis-aligned bounding box).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AABB {
    pub min_x: f64,
    pub min_y: f64,
    pub min_z: f64,
    pub max_x: f64,
    pub max_y: f64,
    pub max_z: f64,
}

/// Convenience alias for Rust-style naming.
pub type Aabb = AABB;
/// Another spelling used in some callers.
pub type BoundingBox = AABB;

impl AABB {
    /// The constructor normalises corners with `min`/`max`, like vanilla.
    pub fn new(min_x: f64, min_y: f64, min_z: f64, max_x: f64, max_y: f64, max_z: f64) -> Self {
        let (lo_x, hi_x) = (min_x.min(max_x), min_x.max(max_x));
        let (lo_y, hi_y) = (min_y.min(max_y), min_y.max(max_y));
        let (lo_z, hi_z) = (min_z.min(max_z), min_z.max(max_z));
        Self {
            min_x: lo_x,
            min_y: lo_y,
            min_z: lo_z,
            max_x: hi_x,
            max_y: hi_y,
            max_z: hi_z,
        }
    }

    /// `new AABB(BlockPos)`.
    pub fn from_block_pos(pos: BlockPos) -> Self {
        Self::new(
            pos.x() as f64,
            pos.y() as f64,
            pos.z() as f64,
            pos.x() as f64 + 1.0,
            pos.y() as f64 + 1.0,
            pos.z() as f64 + 1.0,
        )
    }

    /// `new AABB(Vec3, Vec3)`.
    pub fn from_vec3(begin: Vec3, end: Vec3) -> Self {
        Self::new(begin.x, begin.y, begin.z, end.x, end.y, end.z)
    }

    /// `AABB.unitCubeFromLowerCorner(Vec3)`.
    pub fn unit_cube_from_lower_corner(pos: Vec3) -> Self {
        Self::new(pos.x, pos.y, pos.z, pos.x + 1.0, pos.y + 1.0, pos.z + 1.0)
    }

    /// `AABB.encapsulatingFullBlocks(BlockPos, BlockPos)`.
    pub fn encapsulating_full_blocks(pos0: BlockPos, pos1: BlockPos) -> Self {
        Self::new(
            pos0.x().min(pos1.x()) as f64,
            pos0.y().min(pos1.y()) as f64,
            pos0.z().min(pos1.z()) as f64,
            pos0.x().max(pos1.x()) as f64 + 1.0,
            pos0.y().max(pos1.y()) as f64 + 1.0,
            pos0.z().max(pos1.z()) as f64 + 1.0,
        )
    }

    pub fn min_x(&self) -> f64 {
        self.min_x
    }

    pub fn min_y(&self) -> f64 {
        self.min_y
    }

    pub fn min_z(&self) -> f64 {
        self.min_z
    }

    pub fn max_x(&self) -> f64 {
        self.max_x
    }

    pub fn max_y(&self) -> f64 {
        self.max_y
    }

    pub fn max_z(&self) -> f64 {
        self.max_z
    }

    pub fn set_min_x(mut self, min_x: f64) -> Self {
        self.min_x = min_x;
        self
    }

    pub fn set_min_y(mut self, min_y: f64) -> Self {
        self.min_y = min_y;
        self
    }

    pub fn set_min_z(mut self, min_z: f64) -> Self {
        self.min_z = min_z;
        self
    }

    pub fn set_max_x(mut self, max_x: f64) -> Self {
        self.max_x = max_x;
        self
    }

    pub fn set_max_y(mut self, max_y: f64) -> Self {
        self.max_y = max_y;
        self
    }

    pub fn set_max_z(mut self, max_z: f64) -> Self {
        self.max_z = max_z;
        self
    }

    pub fn min(&self, axis: Axis) -> f64 {
        match axis {
            Axis::X => self.min_x,
            Axis::Y => self.min_y,
            Axis::Z => self.min_z,
        }
    }

    pub fn max(&self, axis: Axis) -> f64 {
        match axis {
            Axis::X => self.max_x,
            Axis::Y => self.max_y,
            Axis::Z => self.max_z,
        }
    }

    /// `AABB#contract`.
    pub fn contract(mut self, xa: f64, ya: f64, za: f64) -> Self {
        if xa < 0.0 {
            self.min_x -= xa;
        } else if xa > 0.0 {
            self.max_x -= xa;
        }
        if ya < 0.0 {
            self.min_y -= ya;
        } else if ya > 0.0 {
            self.max_y -= ya;
        }
        if za < 0.0 {
            self.min_z -= za;
        } else if za > 0.0 {
            self.max_z -= za;
        }
        self
    }

    pub fn expand_towards(self, delta: Vec3) -> Self {
        self.expand_towards_xyz(delta.x, delta.y, delta.z)
    }

    /// `AABB#expandTowards(double, double, double)`.
    pub fn expand_towards_xyz(mut self, xa: f64, ya: f64, za: f64) -> Self {
        if xa < 0.0 {
            self.min_x += xa;
        } else if xa > 0.0 {
            self.max_x += xa;
        }
        if ya < 0.0 {
            self.min_y += ya;
        } else if ya > 0.0 {
            self.max_y += ya;
        }
        if za < 0.0 {
            self.min_z += za;
        } else if za > 0.0 {
            self.max_z += za;
        }
        self
    }

    pub fn inflate(self, x_add: f64, y_add: f64, z_add: f64) -> Self {
        Self::new(
            self.min_x - x_add,
            self.min_y - y_add,
            self.min_z - z_add,
            self.max_x + x_add,
            self.max_y + y_add,
            self.max_z + z_add,
        )
    }

    pub fn inflate_all(self, amount: f64) -> Self {
        self.inflate(amount, amount, amount)
    }

    pub fn deflate(self, x_subtract: f64, y_subtract: f64, z_subtract: f64) -> Self {
        self.inflate(-x_subtract, -y_subtract, -z_subtract)
    }

    pub fn deflate_all(self, amount: f64) -> Self {
        self.inflate_all(-amount)
    }

    pub fn intersect(self, other: Self) -> Self {
        Self::new(
            self.min_x.max(other.min_x),
            self.min_y.max(other.min_y),
            self.min_z.max(other.min_z),
            self.max_x.min(other.max_x),
            self.max_y.min(other.max_y),
            self.max_z.min(other.max_z),
        )
    }

    pub fn minmax(self, other: Self) -> Self {
        Self::new(
            self.min_x.min(other.min_x),
            self.min_y.min(other.min_y),
            self.min_z.min(other.min_z),
            self.max_x.max(other.max_x),
            self.max_y.max(other.max_y),
            self.max_z.max(other.max_z),
        )
    }

    pub fn move_xyz(self, xa: f64, ya: f64, za: f64) -> Self {
        Self::new(
            self.min_x + xa,
            self.min_y + ya,
            self.min_z + za,
            self.max_x + xa,
            self.max_y + ya,
            self.max_z + za,
        )
    }

    pub fn move_vec(self, pos: Vec3) -> Self {
        self.move_xyz(pos.x, pos.y, pos.z)
    }

    pub fn translate(self, xa: f64, ya: f64, za: f64) -> Self {
        self.move_xyz(xa, ya, za)
    }

    pub fn translate_vec(self, pos: Vec3) -> Self {
        self.move_vec(pos)
    }

    pub fn move_block_pos(self, pos: BlockPos) -> Self {
        self.move_xyz(pos.x() as f64, pos.y() as f64, pos.z() as f64)
    }

    pub fn intersects(self, other: Self) -> bool {
        self.intersects_xyz(
            other.min_x,
            other.min_y,
            other.min_z,
            other.max_x,
            other.max_y,
            other.max_z,
        )
    }

    pub fn intersects_xyz(
        self,
        min_x: f64,
        min_y: f64,
        min_z: f64,
        max_x: f64,
        max_y: f64,
        max_z: f64,
    ) -> bool {
        self.min_x < max_x
            && self.max_x > min_x
            && self.min_y < max_y
            && self.max_y > min_y
            && self.min_z < max_z
            && self.max_z > min_z
    }

    pub fn intersects_vec(self, min: Vec3, max: Vec3) -> bool {
        self.intersects_xyz(
            min.x.min(max.x),
            min.y.min(max.y),
            min.z.min(max.z),
            min.x.max(max.x),
            min.y.max(max.y),
            min.z.max(max.z),
        )
    }

    pub fn intersects_block_pos(self, pos: BlockPos) -> bool {
        self.intersects_xyz(
            pos.x() as f64,
            pos.y() as f64,
            pos.z() as f64,
            pos.x() as f64 + 1.0,
            pos.y() as f64 + 1.0,
            pos.z() as f64 + 1.0,
        )
    }

    pub fn contains(self, vec: Vec3) -> bool {
        self.contains_xyz(vec.x, vec.y, vec.z)
    }

    pub fn contains_xyz(self, x: f64, y: f64, z: f64) -> bool {
        x >= self.min_x
            && x < self.max_x
            && y >= self.min_y
            && y < self.max_y
            && z >= self.min_z
            && z < self.max_z
    }

    pub fn size(self) -> f64 {
        (self.x_size() + self.y_size() + self.z_size()) / 3.0
    }

    pub fn get_size(self) -> f64 {
        self.size()
    }

    pub fn x_size(self) -> f64 {
        self.max_x - self.min_x
    }

    pub fn y_size(self) -> f64 {
        self.max_y - self.min_y
    }

    pub fn z_size(self) -> f64 {
        self.max_z - self.min_z
    }

    pub fn get_xsize(self) -> f64 {
        self.x_size()
    }

    pub fn get_ysize(self) -> f64 {
        self.y_size()
    }

    pub fn get_zsize(self) -> f64 {
        self.z_size()
    }

    pub fn center(self) -> Vec3 {
        Vec3::new(
            lerp(0.5, self.min_x, self.max_x),
            lerp(0.5, self.min_y, self.max_y),
            lerp(0.5, self.min_z, self.max_z),
        )
    }

    pub fn get_center(self) -> Vec3 {
        self.center()
    }

    pub fn bottom_center(self) -> Vec3 {
        Vec3::new(
            lerp(0.5, self.min_x, self.max_x),
            self.min_y,
            lerp(0.5, self.min_z, self.max_z),
        )
    }

    pub fn get_bottom_center(self) -> Vec3 {
        self.bottom_center()
    }

    pub fn min_position(self) -> Vec3 {
        Vec3::new(self.min_x, self.min_y, self.min_z)
    }

    pub fn max_position(self) -> Vec3 {
        Vec3::new(self.max_x, self.max_y, self.max_z)
    }

    pub fn of_size(center: Vec3, size_x: f64, size_y: f64, size_z: f64) -> Self {
        Self::of_radius(center, size_x / 2.0, size_y / 2.0, size_z / 2.0)
    }

    pub fn of_radius(center: Vec3, x_add: f64, y_add: f64, z_add: f64) -> Self {
        Self::sized_around(center, x_add, y_add, z_add, x_add, y_add, z_add)
    }

    pub fn sized_around(
        center: Vec3,
        negative_size_x: f64,
        negative_size_y: f64,
        negative_size_z: f64,
        positive_size_x: f64,
        positive_size_y: f64,
        positive_size_z: f64,
    ) -> Self {
        Self::new(
            center.x - negative_size_x,
            center.y - negative_size_y,
            center.z - negative_size_z,
            center.x + positive_size_x,
            center.y + positive_size_y,
            center.z + positive_size_z,
        )
    }

    pub fn distance_to_sqr_vec(self, point: Vec3) -> f64 {
        let dx = (self.min_x - point.x).max(point.x - self.max_x).max(0.0);
        let dy = (self.min_y - point.y).max(point.y - self.max_y).max(0.0);
        let dz = (self.min_z - point.z).max(point.z - self.max_z).max(0.0);
        dx * dx + dy * dy + dz * dz
    }

    pub fn distance_to_sqr(self, other: Self) -> f64 {
        let dx = (self.min_x - other.max_x)
            .max(other.min_x - self.max_x)
            .max(0.0);
        let dy = (self.min_y - other.max_y)
            .max(other.min_y - self.max_y)
            .max(0.0);
        let dz = (self.min_z - other.max_z)
            .max(other.min_z - self.max_z)
            .max(0.0);
        dx * dx + dy * dy + dz * dz
    }

    pub fn has_nan(self) -> bool {
        self.min_x.is_nan()
            || self.min_y.is_nan()
            || self.min_z.is_nan()
            || self.max_x.is_nan()
            || self.max_y.is_nan()
            || self.max_z.is_nan()
    }

    /// `AABB#clip(Vec3, Vec3)`: the first intersection along the segment,
    /// or `None` when the segment does not hit the box.
    pub fn clip(self, from: Vec3, to: Vec3) -> Option<Vec3> {
        let dx = to.x - from.x;
        let dy = to.y - from.y;
        let dz = to.z - from.z;
        let mut scale = 1.0_f64;
        let mut direction: Option<Direction> = None;

        if dx > 1.0e-7 {
            direction = clip_point(
                &mut scale,
                direction,
                dx,
                dy,
                dz,
                self.min_x,
                self.min_y,
                self.max_y,
                self.min_z,
                self.max_z,
                Direction::West,
                from.x,
                from.y,
                from.z,
            );
        } else if dx < -1.0e-7 {
            direction = clip_point(
                &mut scale,
                direction,
                dx,
                dy,
                dz,
                self.max_x,
                self.min_y,
                self.max_y,
                self.min_z,
                self.max_z,
                Direction::East,
                from.x,
                from.y,
                from.z,
            );
        }

        if dy > 1.0e-7 {
            direction = clip_point(
                &mut scale,
                direction,
                dy,
                dz,
                dx,
                self.min_y,
                self.min_z,
                self.max_z,
                self.min_x,
                self.max_x,
                Direction::Down,
                from.y,
                from.z,
                from.x,
            );
        } else if dy < -1.0e-7 {
            direction = clip_point(
                &mut scale,
                direction,
                dy,
                dz,
                dx,
                self.max_y,
                self.min_z,
                self.max_z,
                self.min_x,
                self.max_x,
                Direction::Up,
                from.y,
                from.z,
                from.x,
            );
        }

        if dz > 1.0e-7 {
            direction = clip_point(
                &mut scale,
                direction,
                dz,
                dx,
                dy,
                self.min_z,
                self.min_x,
                self.max_x,
                self.min_y,
                self.max_y,
                Direction::North,
                from.z,
                from.x,
                from.y,
            );
        } else if dz < -1.0e-7 {
            direction = clip_point(
                &mut scale,
                direction,
                dz,
                dx,
                dy,
                self.max_z,
                self.min_x,
                self.max_x,
                self.min_y,
                self.max_y,
                Direction::South,
                from.z,
                from.x,
                from.y,
            );
        }

        direction?;
        Some(from.add_xyz(scale * dx, scale * dy, scale * dz))
    }
}

#[allow(clippy::too_many_arguments)]
fn clip_point(
    scale_reference: &mut f64,
    direction: Option<Direction>,
    da: f64,
    db: f64,
    dc: f64,
    point: f64,
    min_b: f64,
    max_b: f64,
    min_c: f64,
    max_c: f64,
    new_direction: Direction,
    from_a: f64,
    from_b: f64,
    from_c: f64,
) -> Option<Direction> {
    let s = (point - from_a) / da;
    let pb = from_b + s * db;
    let pc = from_c + s * dc;
    if 0.0 < s
        && s < *scale_reference
        && min_b - 1.0e-7 < pb
        && pb < max_b + 1.0e-7
        && min_c - 1.0e-7 < pc
        && pc < max_c + 1.0e-7
    {
        *scale_reference = s;
        Some(new_direction)
    } else {
        direction
    }
}
