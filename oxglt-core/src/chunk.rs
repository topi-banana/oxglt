use oxglt_util::{blockstate::BlockState, pos::BlockPos};

pub struct Chunk<const N: usize> {
    pub sections: [Section; N],
}

impl<const N: usize> Chunk<N> {
    pub fn new() -> Self {
        Self {
            sections: core::array::from_fn(|_| Section::new()),
        }
    }

    /// Returns the index of the section containing `y`, or `None` when `y` is
    /// outside this chunk's vertical range.
    pub const fn section_index(y: i32) -> Option<usize> {
        let index = y >> 4;
        if index >= 0 && (index as usize) < N {
            Some(index as usize)
        } else {
            None
        }
    }

    pub fn section(&self, y: i32) -> Option<&Section> {
        self.sections.get(Self::section_index(y)?)
    }

    pub fn section_mut(&mut self, y: i32) -> Option<&mut Section> {
        self.sections.get_mut(Self::section_index(y)?)
    }

    pub fn get_block_state(&self, pos: BlockPos) -> Option<BlockState> {
        let section = self.section(pos.y())?;
        Some(section.get_block(
            (pos.x() & 15) as usize,
            (pos.y() & 15) as usize,
            (pos.z() & 15) as usize,
        ))
    }

    /// Sets the block state and returns the previous state, or `None` when
    /// `pos.y()` is outside this chunk's vertical range.
    pub fn set_block_state(&mut self, pos: BlockPos, state: BlockState) -> Option<BlockState> {
        let section = self.section_mut(pos.y())?;
        Some(section.set_block(
            (pos.x() & 15) as usize,
            (pos.y() & 15) as usize,
            (pos.z() & 15) as usize,
            state,
        ))
    }
}

impl<const N: usize> Default for Chunk<N> {
    fn default() -> Self {
        Self::new()
    }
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

    /// The section storage is laid out as `[y][z][x]`, like Minecraft's
    /// palette storage.
    pub fn get_block(&self, x: usize, y: usize, z: usize) -> BlockState {
        self.data[y][z][x]
    }

    pub fn set_block(&mut self, x: usize, y: usize, z: usize, state: BlockState) -> BlockState {
        core::mem::replace(&mut self.data[y][z][x], state)
    }
}

impl Default for Section {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignores_positions_outside_the_fixed_section_range() {
        let mut chunk = Chunk::<2>::new();
        let pos = BlockPos::new(0, 15, 0);

        assert_eq!(
            chunk.set_block_state(pos, BlockState::new(1)),
            Some(BlockState::AIR)
        );
        assert_eq!(chunk.get_block_state(pos), Some(BlockState::new(1)));

        let out_of_range = BlockPos::new(0, 32, 0);
        assert_eq!(
            chunk.set_block_state(out_of_range, BlockState::new(1)),
            None
        );
        assert_eq!(chunk.get_block_state(out_of_range), None);
    }
}
