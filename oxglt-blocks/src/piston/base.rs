//! `PistonBaseBlock`: the piston and sticky piston bases. Power changes queue
//! block events (`TRIGGER_EXTEND` / `TRIGGER_CONTRACT` / `TRIGGER_DROP`) that
//! run on a later tick and move blocks through `PistonMovingBlockEntity`.

use alloc::{boxed::Box, vec::Vec};
use oxglt_core::{
    block::{
        Block, FaceSturdyArgs, NeighborChangedArgs, OnPlaceArgs, PushReaction, ShapeArgs,
        TriggerEventArgs, UPDATE_CLIENTS,
    },
    cluster::Cluster,
};
use oxglt_util::{
    blockstate::BlockState,
    direction::Direction,
    pos::BlockPos,
    shape::{Shapes, VoxelShape},
};

use super::{
    PistonType, head_state, is_moving_piston, is_piston_base, is_piston_head, is_pushable,
    moving::{PistonMovingBlockEntity, entity_at, final_tick},
    moving_facing, moving_state, piston_extended, piston_facing, piston_state,
    piston_with_extended, push_reaction,
    structure::PistonStructureResolver,
};

/// `PistonBaseBlock.TRIGGER_EXTEND`.
pub const TRIGGER_EXTEND: i32 = 0;
/// `PistonBaseBlock.TRIGGER_CONTRACT`.
pub const TRIGGER_CONTRACT: i32 = 1;
/// `PistonBaseBlock.TRIGGER_DROP`: retract without pulling, used when the
/// pushed block is still mid-extension.
pub const TRIGGER_DROP: i32 = 2;

pub struct PistonBaseBlock {
    sticky: bool,
}

pub static PISTON: PistonBaseBlock = PistonBaseBlock { sticky: false };
pub static STICKY_PISTON: PistonBaseBlock = PistonBaseBlock { sticky: true };

impl PistonBaseBlock {
    /// `PistonBaseBlock#getNeighborSignal` (26.3): any powered side except the
    /// front, the block's own downward signal, then the neighbors of the block
    /// above except from below. The 26.3 rework dropped the old
    /// `hasSignal(pos.above(), DOWN)` quasi-connectivity probe.
    fn get_neighbor_signal<const N: usize>(
        &self,
        cluster: &Cluster<'_, N>,
        pos: BlockPos,
        push_direction: Direction,
    ) -> bool {
        for direction in Direction::ALL {
            if direction != push_direction
                && cluster.get_signal(pos.relative(direction), direction) > 0
            {
                return true;
            }
        }

        if cluster.get_signal(pos, Direction::Down) > 0 {
            return true;
        }

        let above = pos.above();
        for direction in Direction::ALL {
            if direction != Direction::Down
                && cluster.get_signal(above.relative(direction), direction) > 0
            {
                return true;
            }
        }

        false
    }

    /// `PistonBaseBlock#checkIfExtend`: queue the extend or retract event.
    fn check_if_extend<const N: usize>(
        &self,
        cluster: &mut Cluster<'_, N>,
        pos: BlockPos,
        state: BlockState,
    ) {
        let direction = piston_facing(state);
        let extend = self.get_neighbor_signal(cluster, pos, direction);
        if extend && !piston_extended(state) {
            let mut resolver = PistonStructureResolver::new(pos, direction, true);
            if resolver.resolve(cluster) {
                cluster.add_block_event(pos, state, TRIGGER_EXTEND, direction.index() as i32);
            }
        } else if !extend && piston_extended(state) {
            let pushed_pos = pos.relative(direction).relative(direction);
            let pushed_state = cluster
                .get_block_state(pushed_pos)
                .unwrap_or(BlockState::AIR);
            let mut event = TRIGGER_CONTRACT;
            if is_moving_piston(pushed_state)
                && moving_facing(pushed_state) == direction
                && let Some(entity) = entity_at(cluster, pushed_pos)
                && entity.extending
                && (entity.progress_o < 0.5
                    || cluster.game_time() == entity.last_ticked
                    || cluster.is_handling_tick())
            {
                event = TRIGGER_DROP;
            }
            cluster.add_block_event(pos, state, event, direction.index() as i32);
        }
    }

    /// `PistonBaseBlock#moveBlocks`.
    fn move_blocks<const N: usize>(
        &self,
        cluster: &mut Cluster<'_, N>,
        piston_pos: BlockPos,
        direction: Direction,
        extending: bool,
    ) -> bool {
        let arm_pos = piston_pos.relative(direction);
        if !extending && is_piston_head(cluster.get_block_state(arm_pos).unwrap_or(BlockState::AIR))
        {
            cluster.set_block(arm_pos, BlockState::AIR, 276);
        }

        let mut resolver = PistonStructureResolver::new(piston_pos, direction, extending);
        if !resolver.resolve(cluster) {
            return false;
        }

        // `deleteAfterMove` is a vanilla `HashMap`; its hash iteration order
        // only orders flag-82 air writes whose hooks are piston-move no-ops
        // here, so insertion order is used instead.
        let mut delete_after_move: Vec<(BlockPos, BlockState)> = Vec::new();
        let mut to_push_shapes: Vec<BlockState> = Vec::new();
        for &pos in resolver.to_push() {
            let state = cluster.get_block_state(pos).unwrap_or(BlockState::AIR);
            to_push_shapes.push(state);
            delete_after_move.push((pos, state));
        }

        let to_push: Vec<BlockPos> = resolver.to_push().to_vec();
        let to_destroy: Vec<BlockPos> = resolver.to_destroy().to_vec();
        let mut to_update: Vec<BlockState> = Vec::new();
        let push_direction = if extending {
            direction
        } else {
            direction.opposite()
        };

        for &pos in to_destroy.iter().rev() {
            let state = cluster.get_block_state(pos).unwrap_or(BlockState::AIR);
            // `dropResources` has no item system to drop into yet; the engine's
            // `set_block` already runs `on_remove`, approximating the explicit
            // `affectNeighborsAfterRemoval` call vanilla makes afterwards.
            cluster.set_block(pos, BlockState::AIR, 18);
            to_update.push(state);
        }

        for i in (0..to_push.len()).rev() {
            let pos = to_push[i];
            let target = pos.relative(push_direction);
            delete_after_move.retain(|&(p, _)| p != target);
            let moving = moving_state(direction, PistonType::Default);
            cluster.set_block(target, moving, 324);
            cluster.add_block_entity(Box::new(PistonMovingBlockEntity::new(
                target,
                moving,
                to_push_shapes[i],
                direction,
                extending,
                false,
            )));
            to_update.push(to_push_shapes[i]);
        }

        let ty = if self.sticky {
            PistonType::Sticky
        } else {
            PistonType::Default
        };
        if extending {
            let head = head_state(direction, ty, false);
            let moving = moving_state(direction, ty);
            delete_after_move.retain(|&(p, _)| p != arm_pos);
            cluster.set_block(arm_pos, moving, 324);
            cluster.add_block_entity(Box::new(PistonMovingBlockEntity::new(
                arm_pos, moving, head, direction, true, true,
            )));
        }

        for &(pos, _) in &delete_after_move {
            cluster.set_block(pos, BlockState::AIR, 82);
        }

        // `PistonBaseBlock#moveBlocks` updates the indirect/direct shapes of
        // every vacated position after writing the air blocks.
        for &(pos, old_state) in &delete_after_move {
            cluster.update_indirect_neighbour_shapes(pos, old_state, 2);
            cluster.update_neighbour_shapes(pos, BlockState::AIR, 2);
            cluster.update_indirect_neighbour_shapes(pos, BlockState::AIR, 2);
        }

        let mut update_index = 0;
        for &pos in to_destroy.iter().rev() {
            let state = to_update[update_index];
            update_index += 1;
            cluster.update_indirect_neighbour_shapes(pos, state, 2);
            cluster.update_neighbors_at(pos, state);
        }

        for i in (0..to_push.len()).rev() {
            let state = to_update[update_index];
            update_index += 1;
            cluster.update_neighbors_at(to_push[i], state);
        }

        if extending {
            cluster.update_neighbors_at(arm_pos, head_state(direction, ty, false));
        }

        true
    }
}

impl<const N: usize> Block<N> for PistonBaseBlock {
    /// `PistonBaseBlock#getShape`: extended bases use
    /// `Shapes.rotateAll(Block.boxZ(16.0, 4.0, 16.0))`; retracted bases are a
    /// full cube.
    fn shape(&self, args: ShapeArgs<'_, '_, N>) -> VoxelShape {
        let state = *args.state;
        if piston_extended(state) {
            let base = Shapes::box_z_px(16.0, 4.0, 16.0);
            Shapes::rotate_all(&base, piston_facing(state))
        } else {
            Shapes::block()
        }
    }

    fn on_place(&self, args: OnPlaceArgs<'_, '_, N>) {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        // `!oldState.is(state.getBlock())`: piston and sticky piston are
        // distinct blocks, and EXTENDED toggles must not re-run this.
        if cluster.same_block(*args.old_state, state) {
            return;
        }
        if cluster.get_block_entity(pos).is_none() {
            self.check_if_extend(cluster, pos, state);
        }
    }

    fn neighbor_changed(&self, args: NeighborChangedArgs<'_, '_, N>) {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        self.check_if_extend(cluster, pos, state);
    }

    fn trigger_event(&self, args: TriggerEventArgs<'_, '_, N>) -> bool {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        let direction = piston_facing(state);
        let extended_state = piston_with_extended(state, true);
        let extend = self.get_neighbor_signal(cluster, pos, direction);
        if extend && (args.id == TRIGGER_CONTRACT || args.id == TRIGGER_DROP) {
            cluster.set_block(pos, extended_state, UPDATE_CLIENTS);
            return false;
        }
        if !extend && args.id == TRIGGER_EXTEND {
            return false;
        }

        if args.id == TRIGGER_EXTEND {
            if !self.move_blocks(cluster, pos, direction, true) {
                return false;
            }
            cluster.set_block(pos, extended_state, 67);
            // The extend sound and `gameEvent(BLOCK_ACTIVATE)` have no systems
            // to dispatch into yet.
        } else if args.id == TRIGGER_CONTRACT || args.id == TRIGGER_DROP {
            let arm_pos = pos.relative(direction);
            // `finalTick` on the arm's moving entity, if any (a no-op otherwise).
            final_tick(cluster, arm_pos);

            let ty = if self.sticky {
                PistonType::Sticky
            } else {
                PistonType::Default
            };
            let moving = moving_state(direction, ty);
            cluster.set_block(pos, moving, 276);
            let base_facing = Direction::from_3d_data_value(args.param & 7);
            cluster.add_block_entity(Box::new(PistonMovingBlockEntity::new(
                pos,
                moving,
                piston_state(base_facing, false, self.sticky),
                direction,
                false,
                true,
            )));
            cluster.update_neighbors_at(pos, moving);
            cluster.update_neighbour_shapes(pos, moving, 2);

            if self.sticky {
                let two_pos = arm_pos.relative(direction);
                let pulled_state = cluster.get_block_state(two_pos).unwrap_or(BlockState::AIR);
                let mut piston_piece = false;
                if is_moving_piston(pulled_state)
                    && let Some(entity) = entity_at(cluster, two_pos)
                    && entity.direction == direction
                    && entity.extending
                {
                    final_tick(cluster, two_pos);
                    piston_piece = true;
                }

                if !piston_piece {
                    if args.id != TRIGGER_CONTRACT
                        || pulled_state == BlockState::AIR
                        || !is_pushable(
                            cluster,
                            pulled_state,
                            two_pos,
                            direction.opposite(),
                            false,
                            direction,
                        )
                        || (push_reaction(cluster, pulled_state) != PushReaction::Normal
                            && !is_piston_base(pulled_state))
                    {
                        cluster.remove_block(arm_pos, false);
                    } else {
                        self.move_blocks(cluster, pos, direction, false);
                    }
                }
            } else {
                cluster.remove_block(arm_pos, false);
            }
            // The contract sound and `gameEvent(BLOCK_DEACTIVATE)`.
        }

        true
    }

    fn piston_push_reaction(&self, _state: BlockState) -> PushReaction {
        // `pistonProperties()` registers BLOCK; `isPushable` special-cases
        // piston bases so retracted ones stay pushable.
        PushReaction::Block
    }

    fn is_face_sturdy(&self, _args: FaceSturdyArgs<'_, N>) -> bool {
        // A retracted piston is a full cube with sturdy faces (it conducts no
        // redstone). Without a shape system the extended base approximates
        // the same sturdy faces.
        true
    }
}
