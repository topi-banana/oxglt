//! Shared diode logic (`DiodeBlock`), the common base of the repeater and the
//! comparator.
//!
//! A diode reads its input from the block toward `FACING` and emits its output
//! toward `FACING.getOpposite()`. `FACING` therefore points at the *input* side,
//! matching vanilla: a receiver on the output side queries with a `direction`
//! equal to `FACING` (the direction from the receiver back toward the diode).

use oxglt_core::{cluster::Cluster, scheduler::TickPriority};
use oxglt_util::{blockstate::BlockState, direction::Direction, pos::BlockPos};

use super::{COMPARATOR_BASE, COMPARATOR_COUNT, REPEATER_BASE, REPEATER_COUNT, wire};

/// FACING index in `Direction.Plane.HORIZONTAL` order (NORTH, SOUTH, WEST, EAST).
pub const fn horizontal_facing_index(direction: Direction) -> u16 {
    match direction {
        Direction::North => 0,
        Direction::South => 1,
        Direction::West => 2,
        Direction::East => 3,
        _ => 0,
    }
}

pub const fn horizontal_facing_from_index(index: u16) -> Direction {
    match index {
        0 => Direction::North,
        1 => Direction::South,
        2 => Direction::West,
        _ => Direction::East,
    }
}

/// `Direction#getClockWise` for horizontal directions (N -> E -> S -> W).
pub const fn clockwise(direction: Direction) -> Direction {
    match direction {
        Direction::North => Direction::East,
        Direction::East => Direction::South,
        Direction::South => Direction::West,
        Direction::West => Direction::North,
        _ => direction,
    }
}

/// `Direction#getCounterClockWise` for horizontal directions.
pub const fn counter_clockwise(direction: Direction) -> Direction {
    match direction {
        Direction::North => Direction::West,
        Direction::West => Direction::South,
        Direction::South => Direction::East,
        Direction::East => Direction::North,
        _ => direction,
    }
}

/// `DiodeBlock#isDiode`: a repeater or a comparator.
pub const fn is_diode(state: BlockState) -> bool {
    let raw = state.raw();
    (raw >= REPEATER_BASE && raw < REPEATER_BASE + REPEATER_COUNT)
        || (raw >= COMPARATOR_BASE && raw < COMPARATOR_BASE + COMPARATOR_COUNT)
}

/// The FACING of a diode state.
pub const fn diode_facing(state: BlockState) -> Direction {
    let raw = state.raw();
    if raw >= REPEATER_BASE && raw < REPEATER_BASE + REPEATER_COUNT {
        horizontal_facing_from_index((raw - REPEATER_BASE) / 16)
    } else {
        horizontal_facing_from_index((raw - COMPARATOR_BASE) / 64)
    }
}

/// `DiodeBlock#getInputSignal`: the signal from the block toward FACING, or the
/// POWER of a wire there (wires feed diodes regardless of connection side).
pub fn get_input_signal<const N: usize>(
    cluster: &Cluster<'_, N>,
    pos: BlockPos,
    facing: Direction,
) -> i32 {
    let input_pos = pos.relative(facing);
    let signal = cluster.get_signal(input_pos, facing);
    if signal >= 15 {
        return signal;
    }
    let input_state = cluster
        .get_block_state(input_pos)
        .unwrap_or(BlockState::AIR);
    if wire::is_wire(input_state) {
        signal.max(wire::wire_power(input_state) as i32)
    } else {
        signal
    }
}

/// `DiodeBlock#getAlternateSignal`: the strongest of the two side inputs.
/// `diodes_only` restricts the side inputs to diodes (the repeater's lock).
pub fn get_alternate_signal<const N: usize>(
    cluster: &Cluster<'_, N>,
    pos: BlockPos,
    facing: Direction,
    diodes_only: bool,
) -> i32 {
    let cw = clockwise(facing);
    let ccw = counter_clockwise(facing);
    get_alternate_signal_at(cluster, pos.relative(cw), cw, diodes_only).max(
        get_alternate_signal_at(cluster, pos.relative(ccw), ccw, diodes_only),
    )
}

/// `DiodeBlock#getAlternateSignalAt`.
fn get_alternate_signal_at<const N: usize>(
    cluster: &Cluster<'_, N>,
    pos: BlockPos,
    direction: Direction,
    diodes_only: bool,
) -> i32 {
    let state = cluster.get_block_state(pos).unwrap_or(BlockState::AIR);
    // A wire contributes its POWER, read directly like `get_input_signal` does so
    // a wire's transient `shouldSignal == false` (while it measures its own
    // power) does not zero the side input. Only diodes count toward the lock.
    if wire::is_wire(state) {
        return if diodes_only {
            0
        } else {
            wire::wire_power(state) as i32
        };
    }
    if !diodes_only && super::redstone_block::is_redstone_block(state) {
        // `SignalGetter#getControlInputSignal` special-cases the block of
        // redstone: its weak signal is accepted as a comparator side input.
        return 15;
    }
    let is_input = if diodes_only {
        is_diode(state)
    } else {
        cluster
            .palette()
            .get(state)
            .is_some_and(|block| block.is_signal_source(state))
    };
    if !is_input {
        return 0;
    }
    cluster.get_direct_signal(pos, direction)
}

/// `DiodeBlock#updateNeighborsInFront`: notify the output block and its other
/// neighbors so the emitted signal propagates.
pub fn update_neighbors_in_front<const N: usize>(
    cluster: &mut Cluster<'_, N>,
    pos: BlockPos,
    state: BlockState,
    facing: Direction,
) {
    let front = pos.relative(facing.opposite());
    cluster.neighbor_changed_at(front, state, pos);
    cluster.update_neighbors_at_except_from_facing(front, state, facing);
}

/// Propagates a POWERED change. Vanilla writes with flag 2 and reaches neighbors
/// through shape updates; without a shape system we notify the six neighbors and
/// the output block's neighbors explicitly, like the wire does for POWER.
pub fn notify_powered_change<const N: usize>(
    cluster: &mut Cluster<'_, N>,
    pos: BlockPos,
    state: BlockState,
    facing: Direction,
) {
    cluster.update_neighbors_at(pos, state);
    update_neighbors_in_front(cluster, pos, state, facing);
}

/// `DiodeBlock#shouldPrioritize`: the output block is a diode that is not facing
/// back toward this one, i.e. the signal continues down a diode chain.
pub fn should_prioritize<const N: usize>(
    cluster: &Cluster<'_, N>,
    pos: BlockPos,
    facing: Direction,
) -> bool {
    let opposite = facing.opposite();
    let front_state = cluster
        .get_block_state(pos.relative(opposite))
        .unwrap_or(BlockState::AIR);
    is_diode(front_state) && diode_facing(front_state) != opposite
}

/// `DiodeBlock#canSurviveOn`: a sturdy top face on the given neighbor.
pub fn can_survive_on<const N: usize>(
    cluster: &Cluster<'_, N>,
    neighbor_pos: BlockPos,
    neighbor_state: BlockState,
) -> bool {
    cluster.is_face_sturdy(neighbor_pos, neighbor_state, Direction::Up)
}

/// `DiodeBlock#canSurvive`: a sturdy top face below.
pub fn can_survive<const N: usize>(cluster: &Cluster<'_, N>, pos: BlockPos) -> bool {
    let below = pos.below();
    let state = cluster.get_block_state(below).unwrap_or(BlockState::AIR);
    can_survive_on(cluster, below, state)
}

/// `DiodeBlock#checkTickOnNeighbor` (the default used by the repeater).
#[allow(clippy::too_many_arguments)]
pub fn check_tick_on_neighbor<const N: usize>(
    cluster: &mut Cluster<'_, N>,
    pos: BlockPos,
    state: BlockState,
    facing: Direction,
    delay: usize,
    locked: bool,
    powered: bool,
    should_turn_on: bool,
) {
    if locked {
        return;
    }
    if powered != should_turn_on && !cluster.will_tick_this_tick(pos, state) {
        let priority = if should_prioritize(cluster, pos, facing) {
            TickPriority::ExtremelyHigh
        } else if powered {
            TickPriority::VeryHigh
        } else {
            TickPriority::High
        };
        cluster.schedule_block_tick(pos, state, delay, priority);
    }
}

/// `DiodeBlock#tick` (the default used by the repeater). `with_powered` toggles
/// POWERED while preserving the rest of the state.
#[allow(clippy::too_many_arguments)]
pub fn tick_diode<const N: usize>(
    cluster: &mut Cluster<'_, N>,
    pos: BlockPos,
    state: BlockState,
    facing: Direction,
    delay: usize,
    locked: bool,
    powered: bool,
    should_turn_on: bool,
    with_powered: fn(BlockState, bool) -> BlockState,
) {
    if locked {
        return;
    }
    if powered && !should_turn_on {
        let new_state = with_powered(state, false);
        cluster.set_block(pos, new_state, 2);
        notify_powered_change(cluster, pos, new_state, facing);
    } else if !powered {
        let new_state = with_powered(state, true);
        cluster.set_block(pos, new_state, 2);
        notify_powered_change(cluster, pos, new_state, facing);
        if !should_turn_on {
            cluster.schedule_block_tick(pos, new_state, delay, TickPriority::VeryHigh);
        }
    }
}
