//! `MovingPistonBlock` and `PistonMovingBlockEntity`: the technical block a
//! piston push leaves behind while the moved block travels, and the entity
//! that carries the moved state and finishes the move two ticks later.

use oxglt_core::{
    block::{Block, PushReaction},
    block_entity::{BlockEntity, BlockEntityTickArgs, PreRemoveSideEffectsArgs},
    cluster::Cluster,
};
use oxglt_util::{blockstate::BlockState, direction::Direction, pos::BlockPos};

use super::{is_moving_piston, update_from_neighbour_shapes, update_or_destroy};

pub struct MovingPistonBlock;

pub static MOVING_PISTON_BLOCK: MovingPistonBlock = MovingPistonBlock;

impl<const N: usize> Block<N> for MovingPistonBlock {
    fn has_block_entity(&self, _state: BlockState) -> bool {
        true
    }

    fn piston_push_reaction(&self, _state: BlockState) -> PushReaction {
        PushReaction::Block
    }
}

/// `PistonMovingBlockEntity`. Entity pushing (`moveCollidedEntities`,
/// `moveStuckEntities`) has no entity system to act on yet, and the collision
/// shapes it feeds are not simulated either.
#[derive(Debug, Clone, Copy)]
pub struct PistonMovingBlockEntity {
    pos: BlockPos,
    removed: bool,
    /// The block state being moved.
    pub moved_state: BlockState,
    /// The piston's FACING (not the movement direction of a retraction).
    pub direction: Direction,
    pub extending: bool,
    /// Whether this entity moves a piston base/head rather than a pushed block.
    pub source: bool,
    pub progress: f32,
    pub progress_o: f32,
    pub last_ticked: u64,
}

impl PistonMovingBlockEntity {
    /// `MovingPistonBlock#newMovingBlockEntity`.
    pub fn new(
        pos: BlockPos,
        _block_state: BlockState,
        moved_state: BlockState,
        direction: Direction,
        extending: bool,
        source: bool,
    ) -> Self {
        Self {
            pos,
            removed: false,
            moved_state,
            direction,
            extending,
            source,
            progress: 0.0,
            progress_o: 0.0,
            last_ticked: 0,
        }
    }

    /// `PistonMovingBlockEntity#getPushDirection` / `getMovementDirection`.
    pub fn push_direction(&self) -> Direction {
        if self.extending {
            self.direction
        } else {
            self.direction.opposite()
        }
    }

    /// The shared tail of `finalTick`: place the moved state (air for a source
    /// piston) and notify the landed block. Only runs while the position still
    /// holds a moving piston.
    fn finish_move<const N: usize>(&self, cluster: &mut Cluster<'_, N>, pos: BlockPos) {
        if !is_moving_piston(cluster.get_block_state(pos).unwrap_or(BlockState::AIR)) {
            return;
        }
        let new_state = if self.source {
            BlockState::AIR
        } else {
            update_from_neighbour_shapes(cluster, self.moved_state, pos)
        };
        // `setBlockAndUpdate` then `neighborChanged(pos, newState.getBlock())`.
        cluster.set_block(pos, new_state, 3);
        cluster.neighbor_changed_at(pos, new_state, pos);
    }
}

impl<const N: usize> BlockEntity<N> for PistonMovingBlockEntity {
    fn pos(&self) -> BlockPos {
        self.pos
    }

    fn is_removed(&self) -> bool {
        self.removed
    }

    fn set_removed(&mut self) {
        self.removed = true;
    }

    fn clear_removed(&mut self) {
        self.removed = false;
    }

    fn as_any(&self) -> &dyn core::any::Any {
        self
    }

    fn is_valid_block_state(&self, state: BlockState) -> bool {
        is_moving_piston(state)
    }

    fn pre_remove_side_effects(&mut self, args: PreRemoveSideEffectsArgs<'_, '_, N>) {
        // `finalTick`. The cluster moved this entity out of its slot for the
        // call; it is dropped afterwards, so the progress write is only kept
        // for parity with vanilla.
        if self.progress_o >= 1.0 {
            return;
        }
        self.progress = 1.0;
        self.progress_o = 1.0;
        args.cluster.remove_block_entity(self.pos);
        self.removed = true;
        self.finish_move(args.cluster, self.pos);
    }

    fn tick(&mut self, args: BlockEntityTickArgs<'_, '_, N>) {
        let cluster = args.cluster;
        let pos = *args.position;
        self.last_ticked = cluster.game_time();
        self.progress_o = self.progress;
        if self.progress_o >= 1.0 {
            // The client-only `deathTicks` delay does not apply server-side.
            cluster.remove_block_entity(pos);
            self.removed = true;
            if is_moving_piston(cluster.get_block_state(pos).unwrap_or(BlockState::AIR)) {
                let new_state = update_from_neighbour_shapes(cluster, self.moved_state, pos);
                if new_state == BlockState::AIR {
                    cluster.set_block(pos, self.moved_state, 340);
                    update_or_destroy(cluster, self.moved_state, new_state, pos, 3);
                } else {
                    // No fluid system yet, so the WATERLOGGED reset never runs.
                    cluster.set_block(pos, new_state, 67);
                    cluster.neighbor_changed_at(pos, new_state, pos);
                }
            }
        } else {
            // `moveCollidedEntities` / `moveStuckEntities` run here in vanilla.
            self.progress = (self.progress + 0.5).min(1.0);
        }
    }
}

/// Reads the moving-block entity at `pos`, like
/// `level.getBlockEntity(pos) instanceof PistonMovingBlockEntity`.
pub fn entity_at<const N: usize>(
    cluster: &Cluster<'_, N>,
    pos: BlockPos,
) -> Option<PistonMovingBlockEntity> {
    cluster
        .get_block_entity(pos)?
        .as_any()
        .downcast_ref::<PistonMovingBlockEntity>()
        .copied()
}

/// `PistonMovingBlockEntity#finalTick` for the entity at `pos`: complete the
/// move immediately. A finished entity (`progressO >= 1`) is left to its own
/// tick, and the progress write is unobservable because the entity is removed.
pub fn final_tick<const N: usize>(cluster: &mut Cluster<'_, N>, pos: BlockPos) {
    let Some(entity) = entity_at(cluster, pos) else {
        return;
    };
    if entity.progress_o >= 1.0 {
        return;
    }
    cluster.remove_block_entity(pos);
    entity.finish_move(cluster, pos);
}
