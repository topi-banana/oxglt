use super::block::BlockPos;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChunkPos {
    pub x: i32,
    pub z: i32,
}

impl ChunkPos {
    pub const fn new(x: i32, z: i32) -> Self {
        Self { x, z }
    }

    pub const fn from_block(pos: BlockPos) -> Self {
        pos.chunk_pos()
    }

    /// `ChunkPos.containing(BlockPos)`.
    pub const fn containing(pos: BlockPos) -> Self {
        pos.chunk_pos()
    }

    pub const fn min_block_x(&self) -> i32 {
        self.x << 4
    }

    pub const fn min_block_z(&self) -> i32 {
        self.z << 4
    }
}
