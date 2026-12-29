//! Redstone repeater (`RepeaterBlock`).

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
    REPEATER_BASE, REPEATER_COUNT,
    diode::{self, horizontal_facing_from_index, horizontal_facing_index},
};

pub struct RepeaterBlock;

pub static REPEATER: RepeaterBlock = RepeaterBlock;

pub const fn is_repeater(state: BlockState) -> bool {
    let raw = state.raw();
    raw >= REPEATER_BASE && raw < REPEATER_BASE + REPEATER_COUNT
}

/// Decoded repeater state. Property order matches vanilla: FACING, DELAY,
/// LOCKED, POWERED (POWERED varies fastest).
pub const fn repeater_facing(state: BlockState) -> Direction {
    horizontal_facing_from_index((state.raw() - REPEATER_BASE) / 16)
}

/// DELAY is 1..=4.
pub const fn repeater_delay(state: BlockState) -> u8 {
    (((state.raw() - REPEATER_BASE) / 4) % 4 + 1) as u8
}

pub const fn repeater_locked(state: BlockState) -> bool {
    ((state.raw() - REPEATER_BASE) / 2) % 2 == 1
}

pub const fn repeater_powered(state: BlockState) -> bool {
    (state.raw() - REPEATER_BASE) % 2 == 1
}

pub const fn repeater_state(
    facing: Direction,
    delay: u8,
    locked: bool,
    powered: bool,
) -> BlockState {
    let index = horizontal_facing_index(facing) * 16
        + (delay - 1) as u16 * 4
        + locked as u16 * 2
        + powered as u16;
    BlockState::new(REPEATER_BASE + index)
}

/// `state.setValue(POWERED, powered)`, preserving the other properties.
pub const fn repeater_with_powered(state: BlockState, powered: bool) -> BlockState {
    let index = state.raw() - REPEATER_BASE;
    BlockState::new(REPEATER_BASE + (index / 2) * 2 + powered as u16)
}

/// `state.setValue(LOCKED, locked)`, preserving the other properties.
pub const fn repeater_with_locked(state: BlockState, locked: bool) -> BlockState {
    let index = state.raw() - REPEATER_BASE;
    BlockState::new(REPEATER_BASE + (index / 4) * 4 + locked as u16 * 2 + index % 2)
}

impl RepeaterBlock {
    /// `RepeaterBlock#isLocked`: a powered diode feeding either side input.
    fn is_locked<const N: usize>(
        &self,
        cluster: &Cluster<'_, N>,
        pos: BlockPos,
        state: BlockState,
    ) -> bool {
        diode::get_alternate_signal(cluster, pos, repeater_facing(state), true) > 0
    }

    /// `DiodeBlock#shouldTurnOn`: any input signal.
    fn should_turn_on<const N: usize>(
        &self,
        cluster: &Cluster<'_, N>,
        pos: BlockPos,
        state: BlockState,
    ) -> bool {
        diode::get_input_signal(cluster, pos, repeater_facing(state)) > 0
    }

    /// `RepeaterBlock#getDelay`: DELAY redstone ticks, two game ticks each.
    fn delay(state: BlockState) -> usize {
        repeater_delay(state) as usize * 2
    }
}

impl<const N: usize> Block<N> for RepeaterBlock {
    /// `DiodeBlock#getShape`: `Block.column(16.0, 0.0, 2.0)`.
    fn shape(&self, _args: ShapeArgs<'_, '_, N>) -> VoxelShape {
        Shapes::column_px(16.0, 0.0, 2.0)
    }

    fn on_place(&self, args: OnPlaceArgs<'_, '_, N>) {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        // The engine runs `on_place` for same-block state changes too; vanilla
        // only runs it on a fresh placement.
        if is_repeater(*args.old_state) {
            return;
        }

        // `getStateForPlacement` computes LOCKED; without a placement context we
        // compute it here on a fresh placement.
        let locked = self.is_locked(cluster, pos, state);
        let state = repeater_with_locked(state, locked);
        if state != *args.state {
            cluster.set_block(pos, state, 2);
        }
        diode::update_neighbors_in_front(cluster, pos, state, repeater_facing(state));

        // `setPlacedBy` schedules an initial tick when the input is already
        // present; there is no placement-context hook, so do it here.
        if self.should_turn_on(cluster, pos, state) {
            cluster.schedule_block_tick_normal(pos, state, 1);
        }
    }

    fn on_remove(&self, args: OnRemoveArgs<'_, '_, N>) {
        if args.moved_by_piston || is_repeater(*args.new_state) {
            return;
        }
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        diode::update_neighbors_in_front(cluster, pos, state, repeater_facing(state));
    }

    fn neighbor_changed(&self, args: NeighborChangedArgs<'_, '_, N>) {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        if !diode::can_survive(cluster, pos) {
            // `dropResources` has no item system to drop into yet.
            cluster.remove_block(pos, false);
            for direction in Direction::ALL {
                cluster.update_neighbors_at(pos.relative(direction), state);
            }
            return;
        }

        let locked = self.is_locked(cluster, pos, state);
        let powered = repeater_powered(state);
        let should_turn_on = self.should_turn_on(cluster, pos, state);
        diode::check_tick_on_neighbor(
            cluster,
            pos,
            state,
            repeater_facing(state),
            Self::delay(state),
            locked,
            powered,
            should_turn_on,
        );
    }

    fn update_shape(&self, args: UpdateShapeArgs<'_, '_, N>) -> BlockState {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        if args.direction_to_neighbour == Direction::Down
            && !diode::can_survive_on(cluster, *args.neighbor_pos, *args.neighbor_state)
        {
            return BlockState::AIR;
        }
        if args.direction_to_neighbour.axis() != repeater_facing(state).axis() {
            let locked = self.is_locked(cluster, pos, state);
            repeater_with_locked(state, locked)
        } else {
            state
        }
    }

    fn on_scheduled_tick(&self, args: OnScheduledTickArgs<'_, '_, N>) {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        let locked = self.is_locked(cluster, pos, state);
        let powered = repeater_powered(state);
        let should_turn_on = self.should_turn_on(cluster, pos, state);
        diode::tick_diode(
            cluster,
            pos,
            state,
            repeater_facing(state),
            Self::delay(state),
            locked,
            powered,
            should_turn_on,
            repeater_with_powered,
        );
    }

    fn can_survive(&self, args: CanSurviveArgs<'_, N>) -> bool {
        diode::can_survive(args.cluster, *args.position)
    }

    fn is_signal_source(&self, _state: BlockState) -> bool {
        true
    }

    fn piston_push_reaction(&self, _state: BlockState) -> PushReaction {
        PushReaction::Destroy
    }

    fn get_signal(&self, args: SignalArgs<'_, N>) -> i32 {
        let state = *args.state;
        // `getOutputSignal` is a constant 15 for the repeater.
        if repeater_powered(state) && repeater_facing(state) == args.direction {
            15
        } else {
            0
        }
    }
}
