#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BlockState(u16);

impl BlockState {
    pub const AIR: Self = Self::new(0);

    pub const fn new(id: u16) -> Self {
        Self(id)
    }

    pub const fn raw(&self) -> u16 {
        self.0
    }
}

impl Default for BlockState {
    fn default() -> Self {
        Self::AIR
    }
}
