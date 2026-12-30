//! `PistonHeadBlock`: the extended piston's arm. It survives only while a
//! fitting extended base (or a matching moving piston) sits behind it, breaks
//! that base when removed, and forwards neighbor updates to the base.

use oxglt_core::block::{
    Block, CanSurviveArgs, NeighborChangedArgs, OnRemoveArgs, PushReaction, ShapeArgs,
    UpdateShapeArgs,
};
use oxglt_util::{
    blockstate::BlockState,
    pos::BlockPos,
    shape::{Shapes, VoxelShape},
};

use super::{
    PistonType, head_facing, head_short, head_type, is_moving_piston, is_piston_base,
    is_sticky_piston, moving_facing, piston_extended, piston_facing,
};

pub struct PistonHeadBlock;

pub static PISTON_HEAD: PistonHeadBlock = PistonHeadBlock;

impl PistonHeadBlock {
    /// `PistonHeadBlock#isFittingBase`.
    fn is_fitting_base(&self, arm_state: BlockState, base_state: BlockState) -> bool {
        is_piston_base(base_state)
            && is_sticky_piston(base_state) == (head_type(arm_state) == PistonType::Sticky)
            && piston_extended(base_state)
            && piston_facing(base_state) == head_facing(arm_state)
    }

    fn base_pos(&self, pos: BlockPos, state: BlockState) -> BlockPos {
        pos.relative(head_facing(state).opposite())
    }

    fn can_survive_at<const N: usize>(
        &self,
        cluster: &oxglt_core::cluster::Cluster<'_, N>,
        pos: BlockPos,
        state: BlockState,
    ) -> bool {
        let base_pos = self.base_pos(pos, state);
        let base = cluster.get_block_state(base_pos).unwrap_or(BlockState::AIR);
        self.is_fitting_base(state, base)
            || (is_moving_piston(base) && moving_facing(base) == head_facing(state))
    }
}

impl<const N: usize> Block<N> for PistonHeadBlock {
    /// `PistonHeadBlock#getShape`: platform plus the short or extended rod,
    /// rotated to `FACING`.
    fn shape(&self, args: ShapeArgs<'_, '_, N>) -> VoxelShape {
        let state = *args.state;
        let platform = Shapes::box_z_px(16.0, 0.0, 4.0);
        let rod = if head_short(state) {
            Shapes::box_z_px(4.0, 4.0, 16.0)
        } else {
            Shapes::box_z_px(4.0, 4.0, 20.0)
        };
        let north = Shapes::or(&platform, &rod);
        Shapes::rotate_all(&north, head_facing(state))
    }

    fn can_survive(&self, args: CanSurviveArgs<'_, N>) -> bool {
        self.can_survive_at(args.cluster, *args.position, *args.state)
    }

    fn neighbor_changed(&self, args: NeighborChangedArgs<'_, '_, N>) {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        if self.can_survive_at(cluster, pos, state) {
            // `PistonHeadBlock#neighborChanged` forwards to the base so power
            // reaching the head reaches the piston.
            let base_pos = self.base_pos(pos, state);
            cluster.neighbor_changed_at(base_pos, args.source, pos);
        }
    }

    fn update_shape(&self, args: UpdateShapeArgs<'_, '_, N>) -> BlockState {
        let state = *args.state;
        if args.direction_to_neighbour.opposite() == head_facing(state)
            && !self.can_survive_at(args.cluster, *args.position, state)
        {
            BlockState::AIR
        } else {
            state
        }
    }

    fn on_remove(&self, args: OnRemoveArgs<'_, '_, N>) {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        // `affectNeighborsAfterRemoval` only runs on a block-type change with
        // neighbor updates or a piston move.
        if cluster.same_block(state, *args.new_state) {
            return;
        }
        if (args.flags & 1) == 0 && !args.moved_by_piston {
            return;
        }
        let base_pos = self.base_pos(pos, state);
        let base = cluster.get_block_state(base_pos).unwrap_or(BlockState::AIR);
        if self.is_fitting_base(state, base) {
            // `level.destroyBlock(basePos, true)`: no item system for drops.
            cluster.set_block(base_pos, BlockState::AIR, 3);
        }
    }

    fn piston_push_reaction(&self, _state: BlockState) -> PushReaction {
        PushReaction::Block
    }
}
