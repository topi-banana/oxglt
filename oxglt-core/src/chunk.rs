use alloc::vec::Vec;
use oxglt_util::blockstate::BlockState;

pub struct Chunk {
    pub sections: Vec<Section>,
}

pub struct Section {
    data: [[[BlockState; 16]; 16]; 16],
}

impl Section {
    pub const fn new() -> Self {
        Self {
            data: [[[BlockState::new(0); 16]; 16]; 16],
        }
    }
}

impl Default for Section {
    fn default() -> Self {
        Self::new()
    }
}
