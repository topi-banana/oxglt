//! Pistons (`PistonBaseBlock`, `PistonHeadBlock`, `MovingPistonBlock`,
//! `PistonMovingBlockEntity`, `PistonStructureResolver`) and the sticky
//! slime/honey blocks, mirroring Minecraft Java 26.3.
//!
//! Block state ids continue the redstone ranges (see [`crate::redstone`]).
//! Each block owns a contiguous range laid out like vanilla's
//! `StateDefinition` ordering (the last property varies fastest).

pub mod base;
pub mod head;
pub mod moving;
pub mod sticky;
pub mod structure;

use oxglt_core::{
    block::{CanSurviveArgs, PushReaction, UPDATE_SUPPRESS_DROPS},
    cluster::Cluster,
    palette::Palette,
};
use oxglt_util::{blockstate::BlockState, direction::Direction, pos::BlockPos};

use crate::redstone::{REDSTONE_BLOCK_BASE, REDSTONE_BLOCK_COUNT};

pub use base::{PISTON, PistonBaseBlock, STICKY_PISTON};
pub use head::{PISTON_HEAD, PistonHeadBlock};
pub use moving::{MOVING_PISTON_BLOCK, MovingPistonBlock};
pub use sticky::{HONEY_BLOCK, HoneyBlock, SLIME_BLOCK, SlimeBlock};

/// `PistonType`, ordinal order `DEFAULT, STICKY` like vanilla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PistonType {
    Default = 0,
    Sticky = 1,
}

// Piston base: FACING (6 directions) then EXTENDED (2 values).
pub const PISTON_BASE: u16 = REDSTONE_BLOCK_BASE + REDSTONE_BLOCK_COUNT;
pub const PISTON_COUNT: u16 = 6 * 2; // 12
// Sticky piston: same layout as the piston.
pub const STICKY_PISTON_BASE: u16 = PISTON_BASE + PISTON_COUNT;
pub const STICKY_PISTON_COUNT: u16 = 6 * 2; // 12
// Piston head: FACING (6), TYPE (2) then SHORT (2).
pub const PISTON_HEAD_BASE: u16 = STICKY_PISTON_BASE + STICKY_PISTON_COUNT;
pub const PISTON_HEAD_COUNT: u16 = 6 * 2 * 2; // 24
// Moving piston: FACING (6) then TYPE (2).
pub const MOVING_PISTON_BASE: u16 = PISTON_HEAD_BASE + PISTON_HEAD_COUNT;
pub const MOVING_PISTON_COUNT: u16 = 6 * 2; // 12
// Slime and honey: single states each.
pub const SLIME: BlockState = BlockState::new(MOVING_PISTON_BASE + MOVING_PISTON_COUNT);
pub const HONEY: BlockState = BlockState::new(MOVING_PISTON_BASE + MOVING_PISTON_COUNT + 1);

/// Whether the state is a piston or sticky piston base.
pub const fn is_piston_base(state: BlockState) -> bool {
    let raw = state.raw();
    (raw >= PISTON_BASE && raw < PISTON_BASE + PISTON_COUNT)
        || (raw >= STICKY_PISTON_BASE && raw < STICKY_PISTON_BASE + STICKY_PISTON_COUNT)
}

/// Whether the state is specifically a sticky piston base.
pub const fn is_sticky_piston(state: BlockState) -> bool {
    let raw = state.raw();
    raw >= STICKY_PISTON_BASE && raw < STICKY_PISTON_BASE + STICKY_PISTON_COUNT
}

/// The FACING of a piston base state (`Direction.values()` order).
pub const fn piston_facing(state: BlockState) -> Direction {
    let raw = state.raw();
    let index = if raw >= STICKY_PISTON_BASE {
        (raw - STICKY_PISTON_BASE) / 2
    } else {
        (raw - PISTON_BASE) / 2
    };
    Direction::from_3d_data_value(index as i32)
}

pub const fn piston_extended(state: BlockState) -> bool {
    let raw = state.raw();
    if raw >= STICKY_PISTON_BASE {
        (raw - STICKY_PISTON_BASE) % 2 == 1
    } else {
        (raw - PISTON_BASE) % 2 == 1
    }
}

pub const fn piston_state(facing: Direction, extended: bool, sticky: bool) -> BlockState {
    let base = if sticky {
        STICKY_PISTON_BASE
    } else {
        PISTON_BASE
    };
    BlockState::new(base + facing.index() as u16 * 2 + extended as u16)
}

/// `state.setValue(EXTENDED, extended)`, preserving FACING and the block type.
pub const fn piston_with_extended(state: BlockState, extended: bool) -> BlockState {
    piston_state(piston_facing(state), extended, is_sticky_piston(state))
}

pub const fn is_piston_head(state: BlockState) -> bool {
    let raw = state.raw();
    raw >= PISTON_HEAD_BASE && raw < PISTON_HEAD_BASE + PISTON_HEAD_COUNT
}

pub const fn head_facing(state: BlockState) -> Direction {
    Direction::from_3d_data_value(((state.raw() - PISTON_HEAD_BASE) / 4) as i32)
}

pub const fn head_type(state: BlockState) -> PistonType {
    if ((state.raw() - PISTON_HEAD_BASE) / 2) % 2 == 1 {
        PistonType::Sticky
    } else {
        PistonType::Default
    }
}

pub const fn head_short(state: BlockState) -> bool {
    (state.raw() - PISTON_HEAD_BASE) % 2 == 1
}

pub const fn head_state(facing: Direction, ty: PistonType, short: bool) -> BlockState {
    BlockState::new(PISTON_HEAD_BASE + facing.index() as u16 * 4 + ty as u16 * 2 + short as u16)
}

pub const fn is_moving_piston(state: BlockState) -> bool {
    let raw = state.raw();
    raw >= MOVING_PISTON_BASE && raw < MOVING_PISTON_BASE + MOVING_PISTON_COUNT
}

pub const fn moving_facing(state: BlockState) -> Direction {
    Direction::from_3d_data_value(((state.raw() - MOVING_PISTON_BASE) / 2) as i32)
}

pub const fn moving_type(state: BlockState) -> PistonType {
    if (state.raw() - MOVING_PISTON_BASE) % 2 == 1 {
        PistonType::Sticky
    } else {
        PistonType::Default
    }
}

pub const fn moving_state(facing: Direction, ty: PistonType) -> BlockState {
    BlockState::new(MOVING_PISTON_BASE + facing.index() as u16 * 2 + ty as u16)
}

/// `PistonStructureResolver#isSticky`: slime and honey blocks drag neighbors.
pub const fn is_sticky_block(state: BlockState) -> bool {
    state.raw() == SLIME.raw() || state.raw() == HONEY.raw()
}

/// `PistonStructureResolver#canStickToEachOther`: slime and honey do not stick
/// to each other; any other pair sticks when either side is sticky.
pub const fn can_stick_to_each_other(a: BlockState, b: BlockState) -> bool {
    if (a.raw() == HONEY.raw() && b.raw() == SLIME.raw())
        || (a.raw() == SLIME.raw() && b.raw() == HONEY.raw())
    {
        false
    } else {
        is_sticky_block(a) || is_sticky_block(b)
    }
}

/// The block's `getPistonPushReaction`, defaulting to `NORMAL` for air and
/// unregistered states.
pub fn push_reaction<const N: usize>(cluster: &Cluster<'_, N>, state: BlockState) -> PushReaction {
    cluster
        .palette()
        .get(state)
        .map_or(PushReaction::Normal, |block| {
            block.piston_push_reaction(state)
        })
}

/// The block's `hasBlockEntity`.
pub fn has_block_entity<const N: usize>(cluster: &Cluster<'_, N>, state: BlockState) -> bool {
    cluster
        .palette()
        .get(state)
        .is_some_and(|block| block.has_block_entity(state))
}

/// `PistonBaseBlock#isPushable` (26.3). `direction` is the push direction and
/// `connection_direction` the direction the push comes from (for `PUSH_ONLY`).
pub fn is_pushable<const N: usize>(
    cluster: &Cluster<'_, N>,
    state: BlockState,
    pos: BlockPos,
    direction: Direction,
    allow_destroyable: bool,
    connection_direction: Direction,
) -> bool {
    // `level.getMinY()`/`getMaxY()`: chunks span `[0, 16 * N)` here. There is
    // no world border.
    let max_y = 16 * N as i32 - 1;
    if pos.y() < 0 || pos.y() > max_y {
        return false;
    }

    if state == BlockState::AIR {
        return true;
    }

    // Obsidian, crying obsidian, respawn anchors and reinforced deepslate are
    // hard-coded immovable in vanilla; none are registered here yet.

    if direction == Direction::Down && pos.y() == 0 {
        return false;
    }
    if direction == Direction::Up && pos.y() == max_y {
        return false;
    }

    if is_piston_base(state) {
        // Pistons bypass their `BLOCK` push reaction: only extended ones are
        // immovable.
        if piston_extended(state) {
            return false;
        }
    } else {
        // `getDestroySpeed == -1` (bedrock and friends): no unbreakable blocks
        // are registered here yet.
        match push_reaction(cluster, state) {
            PushReaction::Block => return false,
            PushReaction::Destroy => return allow_destroyable,
            PushReaction::PushOnly => return direction == connection_direction,
            PushReaction::Normal | PushReaction::Ignore => {}
        }
    }

    !has_block_entity(cluster, state)
}

/// `Block#updateFromNeighbourShapes`. There is no shape system yet, so this
/// approximates shape-driven breaking with `canSurvive`: a block that can no
/// longer survive at `pos` turns to air, like `updateShape` returning air.
/// Every pushable block registered today survives anywhere, so this is the
/// identity for them.
pub fn update_from_neighbour_shapes<const N: usize>(
    cluster: &Cluster<'_, N>,
    state: BlockState,
    pos: BlockPos,
) -> BlockState {
    if state == BlockState::AIR {
        return state;
    }
    let Some(block) = cluster.palette().get(state) else {
        return state;
    };
    if block.can_survive(CanSurviveArgs {
        cluster,
        state: &state,
        position: &pos,
    }) {
        state
    } else {
        BlockState::AIR
    }
}

/// `Block#updateOrDestroy`: apply a shape-updated state, destroying the block
/// when the update turned it to air. `dropResources` has no item system to
/// drop into yet.
pub fn update_or_destroy<const N: usize>(
    cluster: &mut Cluster<'_, N>,
    state: BlockState,
    new_state: BlockState,
    pos: BlockPos,
    flags: u32,
) {
    if new_state != state {
        if new_state == BlockState::AIR {
            // `level.destroyBlock(pos, (flags & UPDATE_SUPPRESS_DROPS) == 0)`.
            cluster.set_block(pos, BlockState::AIR, 3);
        } else {
            cluster.set_block(pos, new_state, flags & !UPDATE_SUPPRESS_DROPS);
        }
    }
}

/// Registers all piston and sticky block states.
pub fn register<const N: usize>(palette: &mut Palette<'_, N>) {
    for i in 0..PISTON_COUNT {
        palette.register(BlockState::new(PISTON_BASE + i), &PISTON);
    }
    for i in 0..STICKY_PISTON_COUNT {
        palette.register(BlockState::new(STICKY_PISTON_BASE + i), &STICKY_PISTON);
    }
    for i in 0..PISTON_HEAD_COUNT {
        palette.register(BlockState::new(PISTON_HEAD_BASE + i), &PISTON_HEAD);
    }
    for i in 0..MOVING_PISTON_COUNT {
        palette.register(
            BlockState::new(MOVING_PISTON_BASE + i),
            &MOVING_PISTON_BLOCK,
        );
    }
    palette.register(SLIME, &SLIME_BLOCK);
    palette.register(HONEY, &HONEY_BLOCK);
}

#[cfg(test)]
mod tests;
