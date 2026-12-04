use oxglt_util::{blockstate::BlockState, pos::BlockPos};

use crate::cluster::Cluster;

/// A block entity: the per-position data a block owns, mirroring Minecraft's
/// `BlockEntity`. Unlike [`crate::block::Block`], which is a singleton shared
/// by every state of a block type, each block entity is a distinct object
/// holding its own data, so its hooks take `&mut self`.
///
/// The fields of vanilla's `BlockEntity` base class (`worldPosition` and the
/// `remove` flag) live in the implementing struct alongside its own data.
/// Register entities with [`Cluster::add_block_entity`]; the cluster ticks
/// them in registration order, like `Level#blockEntityTickers`.
pub trait BlockEntity<const N: usize> {
    /// `BlockEntity#getBlockPos` (`TickingBlockEntity#getPos`).
    fn pos(&self) -> BlockPos;

    /// `BlockEntity#isRemoved`. A removed entity never ticks again; the
    /// cluster drops it on its next block-entity pass.
    fn is_removed(&self) -> bool;

    /// `BlockEntity#setRemoved`.
    fn set_removed(&mut self);

    /// `BlockEntity#clearRemoved`.
    fn clear_removed(&mut self);

    /// `BlockEntity#isValidBlockState`. Vanilla checks the block-entity type
    /// registry; there is no registry here yet, so entities accept every
    /// state unless they override this. An entity whose state no longer
    /// validates is skipped by the tick pass, like `BoundTickingBlockEntity`.
    fn is_valid_block_state(&self, _state: BlockState) -> bool {
        true
    }

    /// `BlockEntityTicker#tick(level, pos, state, entity)`. Defaults to a
    /// no-op: vanilla only registers a ticker for states whose block provides
    /// one, and an entity without a ticker does nothing each tick.
    fn tick(&mut self, _args: BlockEntityTickArgs<'_, '_, N>) {}
}

/// Arguments for [`BlockEntity::tick`], mirroring the parameters of
/// `BlockEntityTicker#tick(Level, BlockPos, BlockState, T)`. Like
/// `LevelChunk.BoundTickingBlockEntity`, the state is re-read from chunk
/// storage at tick time rather than cached on the entity.
pub struct BlockEntityTickArgs<'a, 'block, const N: usize> {
    pub cluster: &'a mut Cluster<'block, N>,
    pub state: &'a BlockState,
    pub position: &'a BlockPos,
}
