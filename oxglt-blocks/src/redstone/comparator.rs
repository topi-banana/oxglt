//! Redstone comparator (`ComparatorBlock`).
//!
//! Vanilla keeps the emitted strength in a `ComparatorBlockEntity`; there is no
//! block-entity system here yet, so the strength is stored in an extra `OUTPUT`
//! state property instead. That keeps `getSignal` a cheap, stable read (it must
//! not re-query the input while a wire is mid-power-calculation) and lets the
//! neighbor check compare against the last emitted value, exactly like the block
//! entity does. Container/item-frame analog input arrives with those systems.

use oxglt_core::{
    block::{
        Block, CanSurviveArgs, NeighborChangedArgs, OnPlaceArgs, OnRemoveArgs, OnScheduledTickArgs,
        PushReaction, ShapeArgs, SignalArgs, UpdateShapeArgs,
    },
    cluster::Cluster,
    scheduler::TickPriority,
};
use oxglt_util::{
    blockstate::BlockState,
    direction::Direction,
    pos::BlockPos,
    shape::{Shapes, VoxelShape},
};

use super::{
    COMPARATOR_BASE, COMPARATOR_COUNT,
    diode::{self, horizontal_facing_from_index, horizontal_facing_index},
};

pub struct ComparatorBlock;

pub static COMPARATOR: ComparatorBlock = ComparatorBlock;

/// `ComparatorMode`, ordinal order `COMPARE, SUBTRACT` like vanilla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ComparatorMode {
    Compare = 0,
    Subtract = 1,
}

impl ComparatorMode {
    pub const fn from_index(index: u16) -> Self {
        match index {
            1 => ComparatorMode::Subtract,
            _ => ComparatorMode::Compare,
        }
    }

    pub const fn index(self) -> u16 {
        self as u16
    }
}

pub const fn is_comparator(state: BlockState) -> bool {
    let raw = state.raw();
    raw >= COMPARATOR_BASE && raw < COMPARATOR_BASE + COMPARATOR_COUNT
}

/// Decoded comparator state. Property order is vanilla's FACING, MODE, POWERED
/// plus the block-entity substitute OUTPUT (OUTPUT varies fastest).
pub const fn comparator_facing(state: BlockState) -> Direction {
    horizontal_facing_from_index((state.raw() - COMPARATOR_BASE) / 64)
}

pub const fn comparator_mode(state: BlockState) -> ComparatorMode {
    ComparatorMode::from_index(((state.raw() - COMPARATOR_BASE) / 32) % 2)
}

pub const fn comparator_powered(state: BlockState) -> bool {
    ((state.raw() - COMPARATOR_BASE) / 16) % 2 == 1
}

/// The stored output strength (`ComparatorBlockEntity#getOutputSignal`).
pub const fn comparator_output(state: BlockState) -> u8 {
    ((state.raw() - COMPARATOR_BASE) % 16) as u8
}

pub const fn comparator_state(
    facing: Direction,
    mode: ComparatorMode,
    powered: bool,
    output: u8,
) -> BlockState {
    let index = horizontal_facing_index(facing) * 64
        + mode.index() * 32
        + powered as u16 * 16
        + output as u16;
    BlockState::new(COMPARATOR_BASE + index)
}

/// `state.setValue(POWERED, powered)`, preserving the other properties.
pub const fn comparator_with_powered(state: BlockState, powered: bool) -> BlockState {
    let index = state.raw() - COMPARATOR_BASE;
    BlockState::new(COMPARATOR_BASE + (index / 32) * 32 + powered as u16 * 16 + index % 16)
}

/// `state.setValue(MODE, mode)`, preserving the other properties.
pub const fn comparator_with_mode(state: BlockState, mode: ComparatorMode) -> BlockState {
    let index = state.raw() - COMPARATOR_BASE;
    BlockState::new(COMPARATOR_BASE + (index / 64) * 64 + mode.index() * 32 + index % 32)
}

/// `ComparatorBlockEntity#setOutputSignal`, preserving the other properties.
pub const fn comparator_with_output(state: BlockState, output: u8) -> BlockState {
    let index = state.raw() - COMPARATOR_BASE;
    BlockState::new(COMPARATOR_BASE + (index / 16) * 16 + output as u16)
}

impl ComparatorBlock {
    /// `ComparatorBlock#calculateOutputSignal`.
    fn calculate_output_signal<const N: usize>(
        &self,
        cluster: &Cluster<'_, N>,
        pos: BlockPos,
        state: BlockState,
    ) -> i32 {
        let facing = comparator_facing(state);
        let input = diode::get_input_signal(cluster, pos, facing);
        if comparator_mode(state) == ComparatorMode::Subtract {
            (input - diode::get_alternate_signal(cluster, pos, facing, false)).max(0)
        } else {
            input
        }
    }

    /// `ComparatorBlock#shouldTurnOn`.
    fn should_turn_on<const N: usize>(
        &self,
        cluster: &Cluster<'_, N>,
        pos: BlockPos,
        state: BlockState,
    ) -> bool {
        let facing = comparator_facing(state);
        let input = diode::get_input_signal(cluster, pos, facing);
        if input == 0 {
            return false;
        }
        let side = diode::get_alternate_signal(cluster, pos, facing, false);
        input > side || (input == side && comparator_mode(state) == ComparatorMode::Compare)
    }

    /// `ComparatorBlock#checkTickOnNeighbor`: schedule when the computed output
    /// differs from the stored one, or POWERED no longer matches `shouldTurnOn`.
    fn check_tick_on_neighbor<const N: usize>(
        &self,
        cluster: &mut Cluster<'_, N>,
        pos: BlockPos,
        state: BlockState,
    ) {
        if cluster.will_tick_this_tick(pos, state) {
            return;
        }
        let calculated = self.calculate_output_signal(cluster, pos, state);
        if calculated != comparator_output(state) as i32
            || comparator_powered(state) != self.should_turn_on(cluster, pos, state)
        {
            let priority = if diode::should_prioritize(cluster, pos, comparator_facing(state)) {
                TickPriority::High
            } else {
                TickPriority::Normal
            };
            cluster.schedule_block_tick(pos, state, 2, priority);
        }
    }

    /// `ComparatorBlock#refreshOutputState` (the comparator's `tick`).
    fn refresh_output_state<const N: usize>(
        &self,
        cluster: &mut Cluster<'_, N>,
        pos: BlockPos,
        state: BlockState,
    ) {
        let facing = comparator_facing(state);
        let calculated = self.calculate_output_signal(cluster, pos, state);
        let stored = comparator_output(state) as i32;
        if stored != calculated || comparator_mode(state) == ComparatorMode::Compare {
            let mut new_state = comparator_with_output(state, calculated as u8);
            let should_turn_on = self.should_turn_on(cluster, pos, state);
            let powered = comparator_powered(state);
            if powered && !should_turn_on {
                new_state = comparator_with_powered(new_state, false);
            } else if !powered && should_turn_on {
                new_state = comparator_with_powered(new_state, true);
            }
            if new_state != state {
                cluster.set_block(pos, new_state, 2);
            }
            diode::notify_powered_change(cluster, pos, new_state, facing);
        }
    }
}

impl<const N: usize> Block<N> for ComparatorBlock {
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
        if is_comparator(*args.old_state) {
            return;
        }
        diode::update_neighbors_in_front(cluster, pos, state, comparator_facing(state));

        // `setPlacedBy` schedules an initial tick when the input is already
        // present; there is no placement-context hook, so do it here.
        if self.should_turn_on(cluster, pos, state) {
            cluster.schedule_block_tick_normal(pos, state, 1);
        }
    }

    fn on_remove(&self, args: OnRemoveArgs<'_, '_, N>) {
        if args.moved_by_piston || is_comparator(*args.new_state) {
            return;
        }
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        diode::update_neighbors_in_front(cluster, pos, state, comparator_facing(state));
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
        self.check_tick_on_neighbor(cluster, pos, state);
    }

    fn update_shape(&self, args: UpdateShapeArgs<'_, '_, N>) -> BlockState {
        let state = *args.state;
        if args.direction_to_neighbour == Direction::Down
            && !diode::can_survive_on(args.cluster, *args.neighbor_pos, *args.neighbor_state)
        {
            BlockState::AIR
        } else {
            state
        }
    }

    fn on_scheduled_tick(&self, args: OnScheduledTickArgs<'_, '_, N>) {
        self.refresh_output_state(args.cluster, *args.position, *args.state);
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
        if comparator_powered(state) && comparator_facing(state) == args.direction {
            comparator_output(state) as i32
        } else {
            0
        }
    }
}
