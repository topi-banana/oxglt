//! Redstone torch (`RedstoneTorchBlock`).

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

use super::{TORCH_BASE, TORCH_COUNT};

pub struct RedstoneTorchBlock;

pub static REDSTONE_TORCH: RedstoneTorchBlock = RedstoneTorchBlock;

pub const fn is_torch(state: BlockState) -> bool {
    let raw = state.raw();
    raw >= TORCH_BASE && raw < TORCH_BASE + TORCH_COUNT
}

pub const fn torch_lit(state: BlockState) -> bool {
    state.raw() - TORCH_BASE == 1
}

pub const fn torch_state(lit: bool) -> BlockState {
    BlockState::new(TORCH_BASE + lit as u16)
}

/// `RedstoneTorchBlock#getSignal`: 15 while lit, except toward the block below
/// (`direction == UP` means the receiver is below, i.e. the attachment).
pub(crate) fn torch_signal(lit: bool, direction: Direction) -> i32 {
    if lit && direction != Direction::Up {
        15
    } else {
        0
    }
}

/// `RedstoneTorchBlock#tick`, shared by the standing and wall torches.
/// `with_lit` toggles LIT while preserving the rest of the state.
pub(crate) fn tick_torch<const N: usize>(
    cluster: &mut Cluster<'_, N>,
    pos: BlockPos,
    state: BlockState,
    lit: bool,
    has_signal: bool,
    with_lit: fn(BlockState, bool) -> BlockState,
) {
    cluster.prune_torch_toggles();

    if lit {
        if has_signal {
            cluster.set_block(pos, with_lit(state, false), 3);
            if cluster.is_torch_toggled_too_frequently(pos, true) {
                // `levelEvent(1502, ..)` (the burn-out puff) has no level-event
                // system to dispatch into yet.
                let new_state = cluster
                    .get_block_state(pos)
                    .unwrap_or(with_lit(state, false));
                cluster.schedule_block_tick_normal(pos, new_state, 20);
            }
        }
    } else if !has_signal && !cluster.is_torch_toggled_too_frequently(pos, false) {
        cluster.set_block(pos, with_lit(state, true), 3);
    }
}

/// `RedstoneTorchBlock#neighborChanged`, shared by both torches.
pub(crate) fn neighbor_changed_torch<const N: usize>(
    cluster: &mut Cluster<'_, N>,
    pos: BlockPos,
    state: BlockState,
    lit: bool,
    has_signal: bool,
) {
    if lit == has_signal && !cluster.will_tick_this_tick(pos, state) {
        cluster.schedule_block_tick_normal(pos, state, 2);
    }
}

impl RedstoneTorchBlock {
    /// Standing torch: powered by the block it sits on.
    fn has_neighbor_signal<const N: usize>(&self, cluster: &Cluster<'_, N>, pos: BlockPos) -> bool {
        cluster.get_signal(pos.below(), Direction::Down) > 0
    }
}

impl<const N: usize> Block<N> for RedstoneTorchBlock {
    /// `Blocks.REDSTONE_TORCH` is `.noCollision()`.
    fn has_collision(&self, _state: BlockState) -> bool {
        false
    }

    /// `BaseTorchBlock#getShape`: `Block.column(4.0, 0.0, 10.0)`.
    fn shape(&self, _args: ShapeArgs<'_, '_, N>) -> VoxelShape {
        Shapes::column_px(4.0, 0.0, 10.0)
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
        let has_signal = self.has_neighbor_signal(cluster, pos);
        neighbor_changed_torch(cluster, pos, state, torch_lit(state), has_signal);
    }

    fn update_shape(&self, args: UpdateShapeArgs<'_, '_, N>) -> BlockState {
        let state = *args.state;
        if args.direction_to_neighbour == Direction::Down
            && !args.cluster.is_face_sturdy(
                args.position.below(),
                args.cluster
                    .get_block_state(args.position.below())
                    .unwrap_or(BlockState::AIR),
                Direction::Up,
            )
        {
            BlockState::AIR
        } else {
            state
        }
    }

    fn can_survive(&self, args: CanSurviveArgs<'_, N>) -> bool {
        let below = args.position.below();
        let below_state = args
            .cluster
            .get_block_state(below)
            .unwrap_or(BlockState::AIR);
        args.cluster
            .is_face_sturdy(below, below_state, Direction::Up)
    }

    fn on_scheduled_tick(&self, args: OnScheduledTickArgs<'_, '_, N>) {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        let has_signal = self.has_neighbor_signal(cluster, pos);
        tick_torch(
            cluster,
            pos,
            state,
            torch_lit(state),
            has_signal,
            |_, lit| torch_state(lit),
        );
    }

    fn is_signal_source(&self, _state: BlockState) -> bool {
        true
    }

    fn piston_push_reaction(&self, _state: BlockState) -> PushReaction {
        PushReaction::Destroy
    }

    fn get_signal(&self, args: SignalArgs<'_, N>) -> i32 {
        torch_signal(torch_lit(*args.state), args.direction)
    }
}
