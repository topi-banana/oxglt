//! Observer (`ObserverBlock`).
//!
//! The observer watches the block toward `FACING` and emits a 2-tick pulse from
//! its back (`FACING.getOpposite()`) when that block changes. Vanilla detects the
//! change through `updateShape`; without a shape system we use `neighborChanged`
//! from the watched position, the same channel the rest of the crate approximates
//! shape updates with.

use oxglt_core::{
    block::{
        Block, NeighborChangedArgs, OnPlaceArgs, OnRemoveArgs, OnScheduledTickArgs, SignalArgs,
    },
    cluster::Cluster,
};
use oxglt_util::{blockstate::BlockState, direction::Direction, pos::BlockPos};

use super::{OBSERVER_BASE, OBSERVER_COUNT, diode};

pub struct ObserverBlock;

pub static OBSERVER: ObserverBlock = ObserverBlock;

/// FACING index in `Direction.values()` order (DOWN, UP, NORTH, SOUTH, WEST, EAST).
const fn facing_index(direction: Direction) -> u16 {
    match direction {
        Direction::Down => 0,
        Direction::Up => 1,
        Direction::North => 2,
        Direction::South => 3,
        Direction::West => 4,
        Direction::East => 5,
    }
}

const fn facing_from_index(index: u16) -> Direction {
    match index {
        0 => Direction::Down,
        1 => Direction::Up,
        2 => Direction::North,
        3 => Direction::South,
        4 => Direction::West,
        _ => Direction::East,
    }
}

pub const fn is_observer(state: BlockState) -> bool {
    let raw = state.raw();
    raw >= OBSERVER_BASE && raw < OBSERVER_BASE + OBSERVER_COUNT
}

/// Decoded observer state. Property order matches vanilla: FACING, POWERED
/// (POWERED varies fastest).
pub const fn observer_facing(state: BlockState) -> Direction {
    facing_from_index((state.raw() - OBSERVER_BASE) / 2)
}

pub const fn observer_powered(state: BlockState) -> bool {
    (state.raw() - OBSERVER_BASE) % 2 == 1
}

pub const fn observer_state(facing: Direction, powered: bool) -> BlockState {
    BlockState::new(OBSERVER_BASE + facing_index(facing) * 2 + powered as u16)
}

/// `state.setValue(POWERED, powered)`, preserving FACING.
pub const fn observer_with_powered(state: BlockState, powered: bool) -> BlockState {
    observer_state(observer_facing(state), powered)
}

impl ObserverBlock {
    /// `ObserverBlock#startSignal`: queue the pulse unless one is already pending.
    fn start_signal<const N: usize>(
        &self,
        cluster: &mut Cluster<'_, N>,
        pos: BlockPos,
        state: BlockState,
    ) {
        if !cluster.has_scheduled_block_tick(pos, state) {
            cluster.schedule_block_tick_normal(pos, state, 2);
        }
    }
}

impl<const N: usize> Block<N> for ObserverBlock {
    fn on_place(&self, args: OnPlaceArgs<'_, '_, N>) {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        // The engine runs `on_place` for same-block state changes too; vanilla
        // only runs it on a fresh placement.
        if is_observer(*args.old_state) {
            return;
        }
        // A powered observer placed without a pending tick (e.g. moved by a
        // piston) is turned off and its output cleared. An unpowered observer
        // moved by a piston emits a pulse after its usual delay.
        if observer_powered(state) && !cluster.has_scheduled_block_tick(pos, state) {
            let new_state = observer_with_powered(state, false);
            cluster.set_block(pos, new_state, 2);
            diode::notify_powered_change(cluster, pos, new_state, observer_facing(state));
        } else if args.moved_by_piston && !observer_powered(state) {
            self.start_signal(cluster, pos, state);
        }
    }

    fn on_remove(&self, args: OnRemoveArgs<'_, '_, N>) {
        if is_observer(*args.new_state) {
            return;
        }
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        if observer_powered(state) && cluster.has_scheduled_block_tick(pos, state) {
            let new_state = observer_with_powered(state, false);
            diode::notify_powered_change(cluster, pos, new_state, observer_facing(state));
        }
    }

    fn neighbor_changed(&self, args: NeighborChangedArgs<'_, '_, N>) {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        let watched = pos.relative(observer_facing(state));
        if *args.from_pos == watched && !observer_powered(state) {
            self.start_signal(cluster, pos, state);
        }
    }

    fn on_scheduled_tick(&self, args: OnScheduledTickArgs<'_, '_, N>) {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        let powered = observer_powered(state);
        let new_state = observer_with_powered(state, !powered);
        cluster.set_block(pos, new_state, 2);
        if !powered {
            // Turning on: schedule the end of the pulse two ticks later.
            cluster.schedule_block_tick_normal(pos, new_state, 2);
        }
        diode::notify_powered_change(cluster, pos, new_state, observer_facing(state));
    }

    fn is_signal_source(&self, _state: BlockState) -> bool {
        true
    }

    /// `Blocks.OBSERVER` registers `.instrument(NoteBlockInstrument.BASEDRUM)`.
    fn instrument(&self, _state: BlockState) -> oxglt_core::block::NoteBlockInstrument {
        oxglt_core::block::NoteBlockInstrument::Basedrum
    }

    fn get_signal(&self, args: SignalArgs<'_, N>) -> i32 {
        let state = *args.state;
        if observer_powered(state) && observer_facing(state) == args.direction {
            15
        } else {
            0
        }
    }
}
