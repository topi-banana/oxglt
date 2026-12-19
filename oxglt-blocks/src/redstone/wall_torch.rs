//! Wall redstone torch (`WallRedstoneTorchBlock`).

use oxglt_core::{
    block::{
        Block, NeighborChangedArgs, OnPlaceArgs, OnRemoveArgs, OnScheduledTickArgs, PushReaction,
        SignalArgs,
    },
    cluster::Cluster,
};
use oxglt_util::{blockstate::BlockState, direction::Direction, pos::BlockPos};

use super::{
    WALL_TORCH_BASE, WALL_TORCH_COUNT,
    torch::{neighbor_changed_torch, tick_torch, torch_signal},
};

pub struct WallRedstoneTorchBlock;

pub static WALL_REDSTONE_TORCH: WallRedstoneTorchBlock = WallRedstoneTorchBlock;

pub const fn is_wall_torch(state: BlockState) -> bool {
    let raw = state.raw();
    raw >= WALL_TORCH_BASE && raw < WALL_TORCH_BASE + WALL_TORCH_COUNT
}

/// FACING index in `Direction.Plane.HORIZONTAL` order (NORTH, SOUTH, WEST, EAST).
const fn facing_index(direction: Direction) -> u16 {
    match direction {
        Direction::North => 0,
        Direction::South => 1,
        Direction::West => 2,
        Direction::East => 3,
        _ => 0,
    }
}

const fn facing_from_index(index: u16) -> Direction {
    match index {
        0 => Direction::North,
        1 => Direction::South,
        2 => Direction::West,
        _ => Direction::East,
    }
}

pub const fn wall_torch_facing(state: BlockState) -> Direction {
    facing_from_index((state.raw() - WALL_TORCH_BASE) / 2)
}

pub const fn wall_torch_lit(state: BlockState) -> bool {
    (state.raw() - WALL_TORCH_BASE) % 2 == 1
}

pub const fn wall_torch_state(facing: Direction, lit: bool) -> BlockState {
    BlockState::new(WALL_TORCH_BASE + facing_index(facing) * 2 + lit as u16)
}

pub const fn wall_torch_with_lit(state: BlockState, lit: bool) -> BlockState {
    wall_torch_state(wall_torch_facing(state), lit)
}

impl WallRedstoneTorchBlock {
    /// Wall torch: powered by the block it is attached to (behind `FACING`).
    fn has_neighbor_signal<const N: usize>(
        &self,
        cluster: &Cluster<'_, N>,
        pos: BlockPos,
        state: BlockState,
    ) -> bool {
        let direction = wall_torch_facing(state).opposite();
        cluster.get_signal(pos.relative(direction), direction) > 0
    }
}

impl<const N: usize> Block<N> for WallRedstoneTorchBlock {
    fn on_place(&self, args: OnPlaceArgs<'_, '_, N>) {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        for direction in Direction::ALL {
            cluster.update_neighbors_at(pos.relative(direction), state);
        }
    }

    fn on_remove(&self, args: OnRemoveArgs<'_, '_, N>) {
        if args.moved_by_piston {
            return;
        }
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        for direction in Direction::ALL {
            cluster.update_neighbors_at(pos.relative(direction), state);
        }
    }

    fn neighbor_changed(&self, args: NeighborChangedArgs<'_, '_, N>) {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        let has_signal = self.has_neighbor_signal(cluster, pos, state);
        neighbor_changed_torch(cluster, pos, state, wall_torch_lit(state), has_signal);
    }

    fn on_scheduled_tick(&self, args: OnScheduledTickArgs<'_, '_, N>) {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        let has_signal = self.has_neighbor_signal(cluster, pos, state);
        tick_torch(
            cluster,
            pos,
            state,
            wall_torch_lit(state),
            has_signal,
            wall_torch_with_lit,
        );
    }

    fn is_signal_source(&self, _state: BlockState) -> bool {
        true
    }

    fn piston_push_reaction(&self, _state: BlockState) -> PushReaction {
        PushReaction::Destroy
    }

    fn get_signal(&self, args: SignalArgs<'_, N>) -> i32 {
        torch_signal(wall_torch_lit(*args.state), args.direction)
    }
}
