//! Block of redstone (`RedstoneBlock`).
//!
//! In vanilla the block is a full cube that is not a redstone conductor, is
//! always a signal source, and emits weak power of 15 to every adjacent
//! receiver. It emits no strong/direct power, so it cannot power components
//! through an adjacent conductive block.

use oxglt_core::block::{Block, ConductorArgs, FaceSturdyArgs, PushReaction, SignalArgs};
use oxglt_util::blockstate::BlockState;

use super::REDSTONE_BLOCK_BASE;

pub struct RedstoneBlock;

/// Vanilla 26.x names the block class `PoweredBlock`.
pub type PoweredBlock = RedstoneBlock;

pub static REDSTONE_BLOCK: RedstoneBlock = RedstoneBlock;
/// Alias matching the 26.x vanilla class name.
pub static POWERED_BLOCK: PoweredBlock = RedstoneBlock;

/// The single state of the block of redstone.
pub const REDSTONE_BLOCK_STATE: BlockState = BlockState::new(REDSTONE_BLOCK_BASE);

pub const fn is_redstone_block(state: BlockState) -> bool {
    state.raw() == REDSTONE_BLOCK_STATE.raw()
}

pub const fn redstone_block_state() -> BlockState {
    REDSTONE_BLOCK_STATE
}

impl<const N: usize> Block<N> for RedstoneBlock {
    fn is_signal_source(&self, _state: BlockState) -> bool {
        true
    }

    /// `PoweredBlock#ownSignal` / `BlockBehaviour#getSignal`: weak power 15 in
    /// every direction.
    fn get_signal(&self, _args: SignalArgs<'_, N>) -> i32 {
        15
    }

    /// Blocks of redstone emit no strong power; `BlockBehaviour` defaults
    /// `getDirectSignal` to 0.
    fn get_direct_signal(&self, _args: SignalArgs<'_, N>) -> i32 {
        0
    }

    /// `.isRedstoneConductor(Blocks::never)`: a full cube that does not conduct
    /// redstone.
    fn is_redstone_conductor(&self, _args: ConductorArgs<'_, N>) -> bool {
        false
    }

    /// A full cube still has sturdy faces (redstone dust and diodes can sit on
    /// it even though it does not conduct).
    fn is_face_sturdy(&self, _args: FaceSturdyArgs<'_, N>) -> bool {
        true
    }

    /// Blocks of redstone can be pushed and pulled by pistons.
    fn piston_push_reaction(&self, _state: BlockState) -> PushReaction {
        PushReaction::Normal
    }
}
