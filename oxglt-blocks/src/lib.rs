#![no_std]

extern crate alloc;

pub mod note_block;
pub mod piston;
pub mod redstone;

pub use note_block::{
    DEFAULT_INSTRUMENT, INSTRUMENT_COUNT, NOTE_BLOCK, NOTE_BLOCK_BASE, NOTE_BLOCK_COUNT,
    NOTE_BLOCK_DEFAULT_STATE, NOTE_BLOCK_STATE, NOTE_COUNT, NOTE_VOLUME, NoteBlock,
    NoteBlockInstrument, get_pitch_from_note, is_note_block, note_block_instrument,
    note_block_note, note_block_powered, note_block_state, note_block_with_instrument,
    note_block_with_note, note_block_with_powered,
};

/// Registers every block implementation in this crate into `palette`.
pub fn register<const N: usize>(palette: &mut oxglt_core::palette::Palette<'_, N>) {
    redstone::register(palette);
    piston::register(palette);
    note_block::register(palette);
}
