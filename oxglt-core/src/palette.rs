use alloc::{boxed::Box, vec};
use oxglt_util::blockstate::BlockState;

use crate::block::Block;

pub struct Palette<'block, const N: usize> {
    palette: Box<[Option<&'block dyn Block<N>>]>,
}

impl<'block, const N: usize> Palette<'block, N> {
    pub fn new() -> Self {
        Self {
            palette: vec![None; 65536].into_boxed_slice(),
        }
    }

    pub fn register(&mut self, block_state: BlockState, block: &'block impl Block<N>) {
        self.palette[block_state.raw() as usize] = Some(block);
    }

    pub fn get(&self, block_state: BlockState) -> Option<&'block dyn Block<N>> {
        self.palette[block_state.raw() as usize]
    }
}

impl<'block, const N: usize> Default for Palette<'block, N> {
    fn default() -> Self {
        Self::new()
    }
}
