//! Structure generation world abstraction and generation context.

use alloc::rc::Rc;
use alloc::vec::Vec;

use crate::feature::region::{HeightmapType, Pos};
use crate::math::{LegacyRandom, WorldgenRandom};

use super::registry::{StructureDef, StructureRegistry};

pub(crate) trait StructureWorld {
    fn min_y(&self) -> i32;
    /// `ChunkGenerator.getMinY()`. This differs from the chunk/height-accessor
    /// `minY` for the vanilla superflat generator (0 vs -64).
    fn generator_min_y(&self) -> i32 {
        self.min_y()
    }
    fn height(&self) -> i32;
    fn sea_level(&self) -> i32;
    fn gen_depth(&self) -> i32 {
        self.height()
    }
    fn first_free_height(&mut self, x: i32, z: i32, heightmap: HeightmapType) -> i32;
    fn base_column_heights(&mut self, x: i32, z: i32) -> (i32, i32);
    fn noise_biome(&mut self, quart_x: i32, quart_y: i32, quart_z: i32) -> u16;
    fn biomes_within(&mut self, x: i32, y: i32, z: i32, radius: i32) -> Vec<u16>;
    fn base_column_flags(&mut self, x: i32, z: i32) -> Vec<u8>;
    fn cold_enough_to_snow(&mut self, biome: u16, x: i32, y: i32, z: i32, sea_level: i32) -> bool;

    fn base_column_is_empty(&mut self, x: i32, z: i32, y: i32) -> bool {
        let flags = self.base_column_flags(x, z);
        let idx = y - self.min_y();
        flags.get(idx.max(0) as usize).copied().unwrap_or(0) == 0
    }
    fn base_column_is_solid(&mut self, x: i32, z: i32, y: i32) -> bool {
        let flags = self.base_column_flags(x, z);
        let idx = y - self.min_y();
        flags.get(idx.max(0) as usize).copied().unwrap_or(0) == 1
    }
}

pub(crate) struct StructureContext<'a> {
    pub(crate) world: &'a mut dyn StructureWorld,
    pub(crate) registry: &'a StructureRegistry,
    pub(crate) structure: Rc<StructureDef>,
    pub(crate) seed: i64,
    pub(crate) chunk_x: i32,
    pub(crate) chunk_z: i32,
    pub(crate) random: WorldgenRandom,
}

#[allow(dead_code)]
impl<'a> StructureContext<'a> {
    pub(crate) fn new(
        world: &'a mut dyn StructureWorld,
        registry: &'a StructureRegistry,
        structure: Rc<StructureDef>,
        seed: i64,
        chunk_x: i32,
        chunk_z: i32,
    ) -> Self {
        let mut random = WorldgenRandom::new(LegacyRandom::new(0));
        random.set_large_feature_seed(seed, chunk_x, chunk_z);
        Self {
            world,
            registry,
            structure,
            seed,
            chunk_x,
            chunk_z,
            random,
        }
    }

    pub(crate) fn min_y(&self) -> i32 {
        self.world.min_y()
    }
    pub(crate) fn generator_min_y(&self) -> i32 {
        self.world.generator_min_y()
    }
    pub(crate) fn max_y(&self) -> i32 {
        self.world.min_y() + self.world.height() - 1
    }
    pub(crate) fn height(&self) -> i32 {
        self.world.height()
    }
    pub(crate) fn sea_level(&self) -> i32 {
        self.world.sea_level()
    }
    pub(crate) fn gen_depth(&self) -> i32 {
        self.world.gen_depth()
    }
    pub(crate) fn min_block_x(&self) -> i32 {
        self.chunk_x * 16
    }
    pub(crate) fn min_block_z(&self) -> i32 {
        self.chunk_z * 16
    }
    pub(crate) fn middle_block_x(&self) -> i32 {
        self.chunk_x * 16 + 8
    }
    pub(crate) fn middle_block_z(&self) -> i32 {
        self.chunk_z * 16 + 8
    }

    pub(crate) fn first_free_height(&mut self, x: i32, z: i32, hm: HeightmapType) -> i32 {
        self.world.first_free_height(x, z, hm)
    }
    pub(crate) fn first_occupied_height(&mut self, x: i32, z: i32, hm: HeightmapType) -> i32 {
        self.world.first_free_height(x, z, hm) - 1
    }
    pub(crate) fn base_column_heights(&mut self, x: i32, z: i32) -> (i32, i32) {
        self.world.base_column_heights(x, z)
    }
    pub(crate) fn noise_biome(&mut self, qx: i32, qy: i32, qz: i32) -> u16 {
        self.world.noise_biome(qx, qy, qz)
    }
    pub(crate) fn base_column_flags(&mut self, x: i32, z: i32) -> Vec<u8> {
        self.world.base_column_flags(x, z)
    }
    pub(crate) fn base_column_is_empty(&mut self, x: i32, z: i32, y: i32) -> bool {
        self.world.base_column_is_empty(x, z, y)
    }
    pub(crate) fn base_column_is_solid(&mut self, x: i32, z: i32, y: i32) -> bool {
        self.world.base_column_is_solid(x, z, y)
    }
    pub(crate) fn cold_enough_to_snow(&mut self, biome: u16, x: i32, y: i32, z: i32) -> bool {
        let sea = self.world.sea_level();
        self.world.cold_enough_to_snow(biome, x, y, z, sea)
    }
    fn valid_biome(&self, biome: u16) -> bool {
        self.structure.has_biome(biome)
    }
    pub(crate) fn is_valid_biome_at(&mut self, pos: Pos) -> bool {
        let b = self.world.noise_biome(pos.x >> 2, pos.y >> 2, pos.z >> 2);
        self.valid_biome(b)
    }
    pub(crate) fn could_structure_exist_in_column(
        &mut self,
        block_x: i32,
        block_z: i32,
        min_block_y: i32,
        max_block_y: i32,
    ) -> bool {
        let qx = block_x >> 2;
        let qz = block_z >> 2;
        let min_qy = min_block_y >> 2;
        let max_qy = max_block_y >> 2;
        for qy in min_qy..=max_qy {
            let b = self.world.noise_biome(qx, qy, qz);
            if self.valid_biome(b) {
                return true;
            }
        }
        false
    }
    pub(crate) fn could_valid_biome_exist_in_terrain_column(
        &mut self,
        block_x: i32,
        block_z: i32,
    ) -> bool {
        let min_y = self.world.min_y();
        let max_y = min_y + self.world.height() - 1;
        self.could_structure_exist_in_column(block_x, block_z, min_y - 1, max_y)
    }
    pub(crate) fn could_valid_biome_exist_on_top_of_chunk_center(&mut self) -> bool {
        let x = self.middle_block_x();
        let z = self.middle_block_z();
        self.could_valid_biome_exist_in_terrain_column(x, z)
    }
}

/// Minimal generation stub returned by a structure's `findGenerationPoint`.
pub(crate) struct GenerationStub {
    pub(crate) position: Pos,
    pub(crate) pieces: Vec<super::piece::StructurePiece>,
}

impl GenerationStub {
    pub(crate) fn new(position: Pos, pieces: Vec<super::piece::StructurePiece>) -> Self {
        Self { position, pieces }
    }
}
