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
}
