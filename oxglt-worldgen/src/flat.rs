//! Example of the [`WorldGenerator`] abstraction: a data-driven superflat-style
//! layered generator implementing the same phase pipeline as the vanilla
//! overworld generator.

use alloc::vec::Vec;

use oxglt_core::chunk::Chunk;
use oxglt_util::{
    blockstate::BlockState,
    pos::{BlockPos, ChunkPos},
};

use crate::generator::{GenerationPhase, WorldGenerator};

/// One horizontal layer of a layered (superflat) world.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FlatLayer {
    pub block_state: u16,
    pub height: u32,
}

/// Persistent cache for [`FlatGenerator`].
#[derive(Default)]
pub struct FlatCache {
    /// Number of chunks generated through this instance.
    pub generated_chunks: usize,
}

/// A layered generator, suitable for superflat or plugin worlds.
pub struct FlatGenerator<const N: usize> {
    min_y: i32,
    layers: Vec<FlatLayer>,
    cache: FlatCache,
}

impl<const N: usize> FlatGenerator<N> {
    /// Creates a generator whose layer 0 starts at `min_y`. `layers` are
    /// stacked upward in order; anything above them is air.
    pub fn new(min_y: i32, layers: Vec<FlatLayer>) -> Self {
        Self {
            min_y,
            layers,
            cache: FlatCache::default(),
        }
    }

    pub fn layers(&self) -> &[FlatLayer] {
        &self.layers
    }
}

impl<const N: usize> WorldGenerator<N> for FlatGenerator<N> {
    type Cache = FlatCache;

    fn cache(&self) -> &Self::Cache {
        &self.cache
    }

    fn cache_mut(&mut self) -> &mut Self::Cache {
        &mut self.cache
    }

    fn min_y(&self) -> i32 {
        self.min_y
    }

    fn generate_phase(&mut self, _pos: ChunkPos, phase: GenerationPhase, chunk: &mut Chunk<N>) {
        if phase == GenerationPhase::Features || phase == GenerationPhase::Full {
            self.cache.generated_chunks += 1;
            return;
        }
        if phase != GenerationPhase::Terrain {
            return;
        }
        let mut y = self.min_y;
        for layer in &self.layers {
            let state = BlockState::new(layer.block_state);
            for _ in 0..layer.height {
                for z in 0..16 {
                    for x in 0..16 {
                        chunk.set_block_state(BlockPos::new(x, y, z), state);
                    }
                }
                y += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layered_generator_uses_core_chunk() {
        let mut g = FlatGenerator::<4>::new(
            0,
            alloc::vec![
                FlatLayer {
                    block_state: 88,
                    height: 1
                },
                FlatLayer {
                    block_state: 10,
                    height: 2
                },
                FlatLayer {
                    block_state: 9,
                    height: 1
                },
            ],
        );
        let chunk = g.gen_until(2, -3, GenerationPhase::Full);
        assert_eq!(chunk.min_y(), 0);
        assert_eq!(
            chunk.get_block_state(BlockPos::new(0, 0, 0)).unwrap().raw(),
            88
        );
        assert_eq!(
            chunk
                .get_block_state(BlockPos::new(15, 2, 15))
                .unwrap()
                .raw(),
            10
        );
        assert_eq!(
            chunk.get_block_state(BlockPos::new(5, 3, 5)).unwrap().raw(),
            9
        );
        assert_eq!(
            chunk.get_block_state(BlockPos::new(5, 4, 5)).unwrap().raw(),
            0
        );
        assert_eq!(g.cache().generated_chunks, 1);
    }
}
