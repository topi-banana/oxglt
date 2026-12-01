#[derive(Debug, Clone, Copy)]
pub struct BlockState(u16);

impl BlockState {
    pub const fn new(id: u16) -> Self {
        Self(id)
    }
    pub const fn raw(&self) -> u16 {
        self.0
    }
}
