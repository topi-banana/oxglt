use oxglt_util::blockstate::BlockState;

use crate::block::Block;

pub struct Palette<'block> {
    palette: [Option<&'block dyn Block>; 65536],
}

impl<'block> Palette<'block> {
    pub const fn new() -> Self {
        Self {
            palette: [None; 65536],
        }
    }

    pub fn register(&mut self, block_state: BlockState, block: &'block impl Block) {
        self.palette[block_state.raw() as usize] = Some(block);
    }

    pub fn get(&self, block_state: BlockState) -> Option<&'block dyn Block> {
        self.palette[block_state.raw() as usize]
    }
}

impl<'block> Default for Palette<'block> {
    fn default() -> Self {
        Self::new()
    }
}
