//! Wall redstone torch (`WallRedstoneTorchBlock`).

use oxglt_core::{
    block::{
        Block, CanSurviveArgs, NeighborChangedArgs, OnPlaceArgs, OnRemoveArgs, OnScheduledTickArgs,
        PushReaction, ShapeArgs, SignalArgs, UpdateShapeArgs,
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
    fn can_survive_at<const N: usize>(
        &self,
        cluster: &Cluster<'_, N>,
        pos: BlockPos,
        facing: Direction,
    ) -> bool {
        let relative_pos = pos.relative(facing.opposite());
        let relative_state = cluster
            .get_block_state(relative_pos)
            .unwrap_or(BlockState::AIR);
        cluster.is_face_sturdy(relative_pos, relative_state, facing)
    }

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
    /// `Blocks.REDSTONE_WALL_TORCH` inherits `.noCollision()`.
    fn has_collision(&self, _state: BlockState) -> bool {
        false
    }

    /// `WallTorchBlock#getShape`: `Shapes.rotateHorizontal(Block.boxZ(
    /// 5.0, 3.0, 13.0, 11.0, 16.0))`.
    fn shape(&self, args: ShapeArgs<'_, '_, N>) -> VoxelShape {
        let base = Shapes::box_z_px_xy_y(5.0, 3.0, 13.0, 11.0, 16.0);
        Shapes::rotate_horizontal(&base, wall_torch_facing(*args.state))
    }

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

    fn update_shape(&self, args: UpdateShapeArgs<'_, '_, N>) -> BlockState {
        let state = *args.state;
        let facing = wall_torch_facing(state);
        if args.direction_to_neighbour.opposite() == facing
            && !self.can_survive_at(args.cluster, *args.position, facing)
        {
            BlockState::AIR
        } else {
            state
        }
    }

    fn can_survive(&self, args: CanSurviveArgs<'_, N>) -> bool {
        let state = *args.state;
        self.can_survive_at(args.cluster, *args.position, wall_torch_facing(state))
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
