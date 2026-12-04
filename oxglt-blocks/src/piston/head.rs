//! `PistonHeadBlock`: the extended piston's arm. It survives only while a
//! fitting extended base (or a matching moving piston) sits behind it, breaks
//! that base when removed, and forwards neighbor updates to the base.

use oxglt_core::block::{Block, CanSurviveArgs, NeighborChangedArgs, OnRemoveArgs, PushReaction};
use oxglt_util::{blockstate::BlockState, pos::BlockPos};

use super::{
    PistonType, head_facing, head_type, is_moving_piston, is_piston_base, is_sticky_piston,
    moving_facing, piston_extended, piston_facing,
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
}

impl<const N: usize> Block<N> for PistonHeadBlock {
    fn can_survive(&self, args: CanSurviveArgs<'_, N>) -> bool {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        let base_pos = self.base_pos(pos, state);
        let base = cluster.get_block_state(base_pos).unwrap_or(BlockState::AIR);
        self.is_fitting_base(state, base)
            || (is_moving_piston(base) && moving_facing(base) == head_facing(state))
    }

    fn neighbor_changed(&self, args: NeighborChangedArgs<'_, '_, N>) {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        let base_pos = self.base_pos(pos, state);

        // Vanilla breaks the head through `updateShape` when the base side
        // changes; without a shape system that arrives here as a neighbor
        // change from the base position.
        if *args.from_pos == base_pos
            && !self.can_survive(CanSurviveArgs {
                cluster,
                state: &state,
                position: &pos,
            })
        {
            cluster.remove_block(pos, false);
            return;
        }

        if self.can_survive(CanSurviveArgs {
            cluster,
            state: &state,
            position: &pos,
        }) {
            // `PistonHeadBlock#neighborChanged` forwards to the base so power
            // reaching the head reaches the piston.
            cluster.neighbor_changed_at(base_pos, args.source, pos);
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
