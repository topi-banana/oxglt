use oxglt_util::{blockstate::BlockState, pos::BlockPos};

#[derive(Clone)]
pub struct Chunk<const N: usize> {
    pub sections: [Section; N],
    /// World Y coordinate of the bottom of section 0. Vanilla overworld chunks
    /// start at -64 while the original 0-based clusters use 0.
    min_y: i32,
}

impl<const N: usize> Chunk<N> {
    pub fn new() -> Self {
        Self {
            sections: core::array::from_fn(|_| Section::new()),
            min_y: 0,
        }
    }

    /// Creates an empty chunk whose section 0 covers world Y `min_y..min_y+16`.
    pub fn with_min_y(min_y: i32) -> Self {
        Self {
            sections: core::array::from_fn(|_| Section::new()),
            min_y,
        }
    }

    pub const fn min_y(&self) -> i32 {
        self.min_y
    }

    pub const fn max_y(&self) -> i32 {
        self.min_y + (N as i32) * 16 - 1
    }

    /// Returns the section index containing `y` for this chunk's vertical origin.
    pub fn section_index_for(&self, y: i32) -> Option<usize> {
        let relative = y.checked_sub(self.min_y)?;
        if relative < 0 {
            return None;
        }
        let index = relative >> 4;
        if (index as usize) < N {
            Some(index as usize)
        } else {
            None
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
        self.sections.get(self.section_index_for(y)?)
    }

    pub fn section_mut(&mut self, y: i32) -> Option<&mut Section> {
        let index = self.section_index_for(y)?;
        self.sections.get_mut(index)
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

#[derive(Clone)]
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
