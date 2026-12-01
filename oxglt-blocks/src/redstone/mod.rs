//! Redstone components: dust (wire), torches and wall torches.
//!
//! Block state ids are assigned by this crate because there is no block-state
//! registry yet. Each block owns a contiguous range; the layout within a range
//! mirrors vanilla's `StateDefinition` ordering (the last property varies
//! fastest). `AIR` is id 0 and is left untouched.

pub mod torch;
pub mod wall_torch;
pub mod wire;

use oxglt_core::palette::Palette;
use oxglt_util::blockstate::BlockState;

pub use torch::{REDSTONE_TORCH, RedstoneTorchBlock};
pub use wall_torch::{WALL_REDSTONE_TORCH, WallRedstoneTorchBlock};
pub use wire::{REDSTONE_WIRE, RedstoneWireBlock};

/// `RedstoneSide`, ordinal order `NONE, SIDE, UP` like vanilla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum RedstoneSide {
    None = 0,
    Side = 1,
    Up = 2,
}

impl RedstoneSide {
    pub const fn from_index(index: u32) -> Self {
        match index {
            1 => RedstoneSide::Side,
            2 => RedstoneSide::Up,
            _ => RedstoneSide::None,
        }
    }

    pub const fn index(self) -> u32 {
        self as u32
    }
}

// Wire: NORTH, EAST, SOUTH, WEST (each 3 values) then POWER (16 values).
pub const WIRE_BASE: u16 = 1;
pub const WIRE_COUNT: u16 = 3 * 3 * 3 * 3 * 16; // 1296
// Standing torch: LIT (2 values).
pub const TORCH_BASE: u16 = WIRE_BASE + WIRE_COUNT;
pub const TORCH_COUNT: u16 = 2;
// Wall torch: FACING (4 horizontal) then LIT (2 values).
pub const WALL_TORCH_BASE: u16 = TORCH_BASE + TORCH_COUNT;
pub const WALL_TORCH_COUNT: u16 = 4 * 2; // 8

/// Registers all redstone block states.
pub fn register<const N: usize>(palette: &mut Palette<'_, N>) {
    for i in 0..WIRE_COUNT {
        palette.register(BlockState::new(WIRE_BASE + i), &REDSTONE_WIRE);
    }
    for i in 0..TORCH_COUNT {
        palette.register(BlockState::new(TORCH_BASE + i), &REDSTONE_TORCH);
    }
    for i in 0..WALL_TORCH_COUNT {
        palette.register(BlockState::new(WALL_TORCH_BASE + i), &WALL_REDSTONE_TORCH);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use oxglt_core::{
        block::{Block, ConductorArgs},
        cluster::Cluster,
    };
    use oxglt_util::{direction::Direction, pos::BlockPos};
    use torch::{torch_lit, torch_state};
    use wire::{WireState, wire_power};

    /// A full solid cube: a redstone conductor used as support/power target.
    struct SolidBlock;
    impl<const N: usize> Block<N> for SolidBlock {
        fn is_redstone_conductor(&self, _args: ConductorArgs<'_, N>) -> bool {
            true
        }
    }
    const SOLID: BlockState = BlockState::new(2000);
    const DEFAULT_WIRE: BlockState = WireState {
        power: 0,
        north: RedstoneSide::None,
        east: RedstoneSide::None,
        south: RedstoneSide::None,
        west: RedstoneSide::None,
    }
    .encode();

    fn cluster() -> Cluster<'static, 24> {
        let mut palette = Palette::new();
        register(&mut palette);
        palette.register(SOLID, &SolidBlock);
        Cluster::new(palette)
    }

    fn pos(x: i32, y: i32, z: i32) -> BlockPos {
        BlockPos::new(x, y, z)
    }

    fn power_at(cluster: &Cluster<'static, 24>, x: i32) -> u8 {
        wire_power(cluster.get_block_state(pos(x, 1, 0)).unwrap())
    }

    #[test]
    fn wire_power_decays_along_a_line() {
        let mut c = cluster();
        for x in 0..6 {
            c.set_block(pos(x, 0, 0), SOLID, 3);
        }
        for x in 1..6 {
            c.set_block(pos(x, 1, 0), DEFAULT_WIRE, 3);
        }
        // A lit torch feeds the first wire with 15; each subsequent wire loses 1.
        c.set_block(pos(0, 1, 0), torch_state(true), 3);

        for (x, expected) in (1..6).zip([15, 14, 13, 12, 11]) {
            assert_eq!(power_at(&c, x), expected, "wire at x={x}");
        }
    }

    #[test]
    fn wire_breaks_when_support_removed() {
        let mut c = cluster();
        c.set_block(pos(0, 0, 0), SOLID, 3);
        c.set_block(pos(0, 1, 0), DEFAULT_WIRE, 3);
        assert!(wire::is_wire(c.get_block_state(pos(0, 1, 0)).unwrap()));

        c.set_block(pos(0, 0, 0), BlockState::AIR, 3);
        assert_eq!(c.get_block_state(pos(0, 1, 0)), Some(BlockState::AIR));
    }

    #[test]
    fn wire_connects_to_signal_source_and_climbs_steps() {
        let mut c = cluster();
        c.set_block(pos(0, 0, 0), SOLID, 3);
        c.set_block(pos(0, 1, 0), DEFAULT_WIRE, 3);
        // Torch to the west -> SIDE connection.
        c.set_block(pos(-1, 0, 0), SOLID, 3);
        c.set_block(pos(-1, 1, 0), torch_state(true), 3);
        // Solid step to the east with a free top -> UP connection.
        c.set_block(pos(1, 1, 0), SOLID, 3);

        let wire = WireState::decode(c.get_block_state(pos(0, 1, 0)).unwrap());
        assert_eq!(wire.west, RedstoneSide::Side);
        assert_eq!(wire.east, RedstoneSide::Up);
    }

    #[test]
    fn torch_powers_above_but_not_its_attachment() {
        let mut c = cluster();
        c.set_block(pos(0, 0, 0), SOLID, 3);
        c.set_block(pos(0, 1, 0), torch_state(true), 3);
        c.set_block(pos(0, 2, 0), SOLID, 3);

        // The block above the torch is powered...
        assert_eq!(c.get_signal(pos(0, 2, 0), Direction::Down), 15);
        // ...but the attachment below is not.
        assert_eq!(c.get_signal(pos(0, 0, 0), Direction::Up), 0);
    }

    #[test]
    fn torch_turns_off_when_attachment_powered() {
        let mut c = cluster();
        c.set_block(pos(0, 0, 0), SOLID, 3);
        c.set_block(pos(0, 1, 0), torch_state(true), 3);
        assert!(torch_lit(c.get_block_state(pos(0, 1, 0)).unwrap()));

        // Power the attachment from the side with another torch.
        c.set_block(pos(1, -1, 0), SOLID, 3);
        c.set_block(pos(1, 0, 0), torch_state(true), 3);
        // Notify the torch so it re-evaluates (vanilla reaches it via updates).
        c.set_block(pos(1, 1, 0), SOLID, 3);

        c.tick();
        c.tick();
        assert!(!torch_lit(c.get_block_state(pos(0, 1, 0)).unwrap()));
    }

    #[test]
    fn torch_burns_out_when_toggled_too_frequently() {
        let mut c = cluster();
        c.set_block(pos(0, 0, 0), SOLID, 3);
        c.set_block(pos(0, 1, 0), torch_state(true), 3);
        c.set_block(pos(1, -1, 0), SOLID, 3);

        // Drive a fast clock: power/unpower the attachment and notify the torch.
        for _ in 0..10 {
            c.set_block(pos(1, 0, 0), torch_state(true), 3);
            c.set_block(pos(1, 1, 0), SOLID, 3);
            c.tick();
            c.tick();
            c.set_block(pos(1, 0, 0), BlockState::AIR, 3);
            c.set_block(pos(1, 1, 0), BlockState::AIR, 3);
            c.tick();
            c.tick();
        }

        // After 8+ toggles within 60 ticks the torch burns out and stays off
        // even though the attachment is no longer powered.
        assert!(!torch_lit(c.get_block_state(pos(0, 1, 0)).unwrap()));
        assert!(c.is_torch_toggled_too_frequently(pos(0, 1, 0), false));
    }
}
