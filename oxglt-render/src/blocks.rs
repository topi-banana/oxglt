//! Built-in block catalog used by the renderer.
//!
//! `oxglt-core` stores block states as raw 16-bit ids and does not ship a
//! block registry. The renderer understands every state defined by
//! `oxglt-blocks` and also reserves ids 2000..=2003 for solid cube variants
//! used by the CLI and GUI demo (`stone`, `oak_planks`, `bricks`) plus the
//! translucent non-conductive `tinted_glass` stand-in.

use oxglt_blocks::glass_pane::is_glass_pane;
use oxglt_blocks::note_block::is_note_block;
use oxglt_blocks::piston::{HONEY, SLIME, is_piston_base, is_piston_head};
use oxglt_blocks::redstone::observer::is_observer;
use oxglt_blocks::redstone::redstone_block::is_redstone_block;
use oxglt_blocks::tnt::is_tnt;
use oxglt_util::blockstate::BlockState;

pub const STONE: BlockState = BlockState::new(2000);
pub const OAK_PLANKS: BlockState = BlockState::new(2001);
pub const BRICKS: BlockState = BlockState::new(2002);
pub const TINTED_GLASS: BlockState = BlockState::new(2003);
pub const SOLID_STATES: [BlockState; 4] = [STONE, OAK_PLANKS, BRICKS, TINTED_GLASS];

pub fn is_solid_state(state: BlockState) -> bool {
    SOLID_STATES.contains(&state)
}

pub const fn solid_model_name(state: BlockState) -> &'static str {
    match state.raw() {
        2000 => "stone",
        2001 => "oak_planks",
        2002 => "bricks",
        2003 => "tinted_glass",
        _ => "stone",
    }
}

/// Whether a state is a full opaque cube that hides adjacent block faces.
pub fn is_opaque_cube(state: BlockState) -> bool {
    (is_solid_state(state) && state != TINTED_GLASS)
        || is_observer(state)
        || is_piston_base(state)
        || is_note_block(state)
        || is_tnt(state)
        || is_redstone_block(state)
}

/// Whether a full-cube block has translucent/semi-transparent rendering.
pub fn is_translucent_full_cube(state: BlockState) -> bool {
    state == TINTED_GLASS || state == SLIME || state == HONEY
}

/// Whether a state should be drawn in the back-to-front translucent pass.
pub fn is_translucent(state: BlockState) -> bool {
    is_translucent_full_cube(state) || is_glass_pane(state)
}

/// Whether a state is one of the full cubes (including translucent ones).
pub fn is_full_cube(state: BlockState) -> bool {
    is_opaque_cube(state) || is_piston_head(state) || is_translucent_full_cube(state)
}
