//! Built-in block catalog used by the renderer.
//!
//! `oxglt-core` stores block states as raw 16-bit ids and does not ship a
//! block registry. The renderer understands every state defined by
//! `oxglt-blocks` and also reserves ids 2000..=2002 for the three solid cube
//! variants used by the CLI and GUI demo (`stone`, `oak_planks`, `bricks`).

use oxglt_blocks::note_block::is_note_block;
use oxglt_blocks::piston::{HONEY, SLIME, is_piston_base, is_piston_head};
use oxglt_blocks::redstone::observer::is_observer;
use oxglt_blocks::redstone::redstone_block::is_redstone_block;
use oxglt_blocks::tnt::is_tnt;
use oxglt_util::blockstate::BlockState;

pub const STONE: BlockState = BlockState::new(2000);
pub const OAK_PLANKS: BlockState = BlockState::new(2001);
pub const BRICKS: BlockState = BlockState::new(2002);
pub const SOLID_STATES: [BlockState; 3] = [STONE, OAK_PLANKS, BRICKS];

pub fn is_solid_state(state: BlockState) -> bool {
    SOLID_STATES.contains(&state)
}

pub const fn solid_model_name(state: BlockState) -> &'static str {
    match state.raw() {
        2000 => "stone",
        2001 => "oak_planks",
        2002 => "bricks",
        _ => "stone",
    }
}

/// Whether a state is a full opaque cube that hides adjacent block faces.
pub fn is_opaque_cube(state: BlockState) -> bool {
    is_solid_state(state)
        || is_observer(state)
        || is_piston_base(state)
        || is_note_block(state)
        || is_tnt(state)
        || is_redstone_block(state)
}

/// Whether a full-cube block has translucent/semi-transparent rendering.
pub fn is_translucent_full_cube(state: BlockState) -> bool {
    state == SLIME || state == HONEY
}

/// Whether a state is one of the full cubes (including translucent ones).
pub fn is_full_cube(state: BlockState) -> bool {
    is_opaque_cube(state) || is_piston_head(state) || is_translucent_full_cube(state)
}
