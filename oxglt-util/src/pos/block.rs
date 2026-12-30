use super::chunk::ChunkPos;
use crate::{
    direction::Direction,
    math::{Vec3, floor_i32},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlockPos {
    x: i32,
    y: i32,
    z: i32,
}

impl BlockPos {
    pub const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }

    /// `BlockPos.containing(double, double, double)`.
    pub fn containing(x: f64, y: f64, z: f64) -> Self {
        Self::new(floor_i32(x), floor_i32(y), floor_i32(z))
    }

    /// `BlockPos.containing(Position)` for a `Vec3`.
    pub fn containing_vec(pos: Vec3) -> Self {
        Self::containing(pos.x, pos.y, pos.z)
    }

    pub const fn x(&self) -> i32 {
        self.x
    }

    pub const fn y(&self) -> i32 {
        self.y
    }

    pub const fn z(&self) -> i32 {
        self.z
    }

    pub const fn offset(&self, dx: i32, dy: i32, dz: i32) -> Self {
        Self::new(self.x + dx, self.y + dy, self.z + dz)
    }

    pub const fn chunk_pos(&self) -> ChunkPos {
        ChunkPos::new(self.x >> 4, self.z >> 4)
    }

    /// `BlockPos.relative(Direction)`.
    pub const fn relative(&self, direction: Direction) -> Self {
        let (dx, dy, dz) = direction.normal();
        Self::new(self.x + dx, self.y + dy, self.z + dz)
    }

    pub const fn above(&self) -> Self {
        Self::new(self.x, self.y + 1, self.z)
    }

    pub const fn below(&self) -> Self {
        Self::new(self.x, self.y - 1, self.z)
    }

    /// `BlockPos#atY(int)`.
    pub const fn at_y(&self, y: i32) -> Self {
        Self::new(self.x, y, self.z)
    }

    /// `Vec3i#distToCenterSqr(double, double, double)`.
    pub fn dist_to_center_sqr(&self, x: f64, y: f64, z: f64) -> f64 {
        let dx = self.x as f64 + 0.5 - x;
        let dy = self.y as f64 + 0.5 - y;
        let dz = self.z as f64 + 0.5 - z;
        dx * dx + dy * dy + dz * dz
    }

    /// `Vec3i#compareTo(Vec3i)`: compares Y, then Z, then X.
    pub fn compare_yzx(&self, other: &Self) -> core::cmp::Ordering {
        self.y
            .cmp(&other.y)
            .then_with(|| self.z.cmp(&other.z))
            .then_with(|| self.x.cmp(&other.x))
    }
}
