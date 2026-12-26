use alloc::{boxed::Box, vec, vec::Vec};
use oxglt_util::blockstate::BlockState;

use crate::block::Block;

pub struct Palette<'block, const N: usize> {
    palette: Box<[Option<&'block dyn Block<N>>]>,
    /// Distinct block implementations in registration order, used to derive a
    /// stable type id (like vanilla's `Block` identity for scheduled ticks).
    blocks: Vec<&'block dyn Block<N>>,
}

impl<'block, const N: usize> Palette<'block, N> {
    pub fn new() -> Self {
        Self {
            palette: vec![None; 65536].into_boxed_slice(),
            blocks: Vec::new(),
        }
    }

    pub fn register(&mut self, block_state: BlockState, block: &'block impl Block<N>) {
        let block: &'block dyn Block<N> = block;
        if !self.blocks.iter().any(|known| core::ptr::eq(*known, block)) {
            self.blocks.push(block);
        }
        self.palette[block_state.raw() as usize] = Some(block);
    }

    pub fn get(&self, block_state: BlockState) -> Option<&'block dyn Block<N>> {
        self.palette[block_state.raw() as usize]
    }

    /// Stable id of the block implementation for `block_state`, shared by all
    /// states registered with the same `Block` value.
    pub fn block_type_id(&self, block_state: BlockState) -> Option<usize> {
        let block = self.get(block_state)?;
        self.blocks
            .iter()
            .position(|known| core::ptr::eq(*known, block))
    }
}

impl<'block, const N: usize> Default for Palette<'block, N> {
    fn default() -> Self {
        Self::new()
    }
}
