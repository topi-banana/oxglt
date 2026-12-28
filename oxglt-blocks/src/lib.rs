#![no_std]

extern crate alloc;

pub mod glass_pane;
pub mod note_block;
pub mod piston;
pub mod redstone;
pub mod tnt;

pub use glass_pane::{
    DEFAULT_GLASS_PANE_STATE, GLASS_PANE, GLASS_PANE_BASE, GLASS_PANE_BLOCK, GLASS_PANE_COUNT,
    GLASS_PANE_DEFAULT_STATE, GLASS_PANE_EXPLOSION_RESISTANCE, GLASS_PANE_INSTRUMENT,
    GLASS_PANE_STATE, GLASS_PANE_STRENGTH, GlassPane, GlassPaneBlock, GlassPaneState,
    IronBarsBlock, attaches_to, connects_to_neighbor, glass_pane_east, glass_pane_north,
    glass_pane_side, glass_pane_south, glass_pane_state, glass_pane_waterlogged, glass_pane_west,
    glass_pane_with_connection, glass_pane_with_east, glass_pane_with_north, glass_pane_with_south,
    glass_pane_with_waterlogged, glass_pane_with_west, is_glass_pane,
};
pub use note_block::{
    DEFAULT_INSTRUMENT, INSTRUMENT_COUNT, NOTE_BLOCK, NOTE_BLOCK_BASE, NOTE_BLOCK_COUNT,
    NOTE_BLOCK_DEFAULT_STATE, NOTE_BLOCK_STATE, NOTE_COUNT, NOTE_VOLUME, NoteBlock,
    NoteBlockInstrument, get_pitch_from_note, is_note_block, note_block_instrument,
    note_block_note, note_block_powered, note_block_state, note_block_with_instrument,
    note_block_with_note, note_block_with_powered,
};
pub use tnt::{
    DEFAULT_EXPLOSION_POWER, DEFAULT_FUSE, DEFAULT_UNSTABLE, PrimedTnt, TNT, TNT_BASE, TNT_BLOCK,
    TNT_BLOCK_BASE, TNT_BLOCK_COUNT, TNT_BLOCK_DEFAULT_STATE, TNT_BLOCK_STATE,
    TNT_BLOCK_UNSTABLE_STATE, TNT_COUNT, TNT_DEFAULT_STATE, TNT_EXPLOSION_POWER,
    TNT_EXPLOSION_RADIUS, TNT_FUSE, TNT_STATE, TNT_UNSTABLE_STATE, Tnt, TntBlock, TntEntity,
    entity_at, explode_at, explode_primed, get_primed_tnt, is_tnt, is_tnt_block, is_tnt_unstable,
    on_caught_fire, on_destroyed_by_explosion, on_destroyed_by_explosion_with_roll,
    player_will_destroy, prime, prime_tnt, primed_tnt_at, tnt_block_state, tnt_block_unstable,
    tnt_block_with_unstable, tnt_entity_at, tnt_state, tnt_unstable, tnt_with_unstable,
    was_exploded, was_exploded_with_roll,
};

/// Alias module matching the `TntBlock` class name.
pub mod tnt_block {
    pub use crate::tnt::*;
}

/// Registers every block implementation in this crate into `palette`.
pub fn register<const N: usize>(palette: &mut oxglt_core::palette::Palette<'_, N>) {
    redstone::register(palette);
    piston::register(palette);
    note_block::register(palette);
    tnt::register(palette);
    glass_pane::register(palette);
}
