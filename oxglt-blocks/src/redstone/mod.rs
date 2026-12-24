//! Redstone components: dust (wire), torches, wall torches, repeaters,
//! comparators, observers and the block of redstone.
//!
//! Block state ids are assigned by this crate because there is no block-state
//! registry yet. Each block owns a contiguous range; the layout within a range
//! mirrors vanilla's `StateDefinition` ordering (the last property varies
//! fastest). `AIR` is id 0 and is left untouched.

pub mod comparator;
pub mod diode;
pub use crate::note_block;
pub mod observer;
pub mod redstone_block;
pub mod repeater;
pub mod torch;
pub mod wall_torch;
pub mod wire;

use oxglt_core::palette::Palette;
use oxglt_util::blockstate::BlockState;

pub use comparator::{COMPARATOR, ComparatorBlock};
pub use observer::{OBSERVER, ObserverBlock};
pub use redstone_block::{
    POWERED_BLOCK, PoweredBlock, REDSTONE_BLOCK, REDSTONE_BLOCK_STATE, RedstoneBlock,
    is_redstone_block, redstone_block_state,
};
pub use repeater::{REPEATER, RepeaterBlock};
pub use torch::{REDSTONE_TORCH, RedstoneTorchBlock};
pub use wall_torch::{WALL_REDSTONE_TORCH, WallRedstoneTorchBlock};
pub use wire::{REDSTONE_WIRE, RedstoneWireBlock};

pub use crate::note_block::{
    DEFAULT_INSTRUMENT as NOTE_BLOCK_DEFAULT_INSTRUMENT,
    INSTRUMENT_COUNT as NOTE_BLOCK_INSTRUMENT_COUNT, NOTE_BLOCK, NOTE_BLOCK_BASE, NOTE_BLOCK_COUNT,
    NOTE_BLOCK_STATE, NOTE_COUNT, NOTE_VOLUME, NoteBlock, NoteBlockInstrument, get_pitch_from_note,
    is_note_block, note_block_instrument, note_block_note, note_block_powered, note_block_state,
    note_block_with_instrument, note_block_with_note, note_block_with_powered,
};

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
// Repeater: FACING (4 horizontal), DELAY (4), LOCKED (2) then POWERED (2).
pub const REPEATER_BASE: u16 = WALL_TORCH_BASE + WALL_TORCH_COUNT;
pub const REPEATER_COUNT: u16 = 4 * 4 * 2 * 2; // 64
// Comparator: FACING (4 horizontal), MODE (2), POWERED (2) then OUTPUT (16).
// OUTPUT stands in for vanilla's ComparatorBlockEntity output signal.
pub const COMPARATOR_BASE: u16 = REPEATER_BASE + REPEATER_COUNT;
pub const COMPARATOR_COUNT: u16 = 4 * 2 * 2 * 16; // 256
// Observer: FACING (6 directions) then POWERED (2 values).
pub const OBSERVER_BASE: u16 = COMPARATOR_BASE + COMPARATOR_COUNT;
pub const OBSERVER_COUNT: u16 = 6 * 2; // 12
// Redstone block: a single state (no properties).
pub const REDSTONE_BLOCK_BASE: u16 = OBSERVER_BASE + OBSERVER_COUNT;
pub const REDSTONE_BLOCK_COUNT: u16 = 1;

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
    for i in 0..REPEATER_COUNT {
        palette.register(BlockState::new(REPEATER_BASE + i), &REPEATER);
    }
    for i in 0..COMPARATOR_COUNT {
        palette.register(BlockState::new(COMPARATOR_BASE + i), &COMPARATOR);
    }
    for i in 0..OBSERVER_COUNT {
        palette.register(BlockState::new(OBSERVER_BASE + i), &OBSERVER);
    }
    for i in 0..REDSTONE_BLOCK_COUNT {
        palette.register(BlockState::new(REDSTONE_BLOCK_BASE + i), &REDSTONE_BLOCK);
    }
}

#[cfg(test)]
mod tests;
