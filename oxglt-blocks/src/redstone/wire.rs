//! Redstone dust (`RedStoneWireBlock`).

use core::sync::atomic::{AtomicBool, Ordering};

use oxglt_core::{
    block::{Block, CanSurviveArgs, NeighborChangedArgs, OnPlaceArgs, OnRemoveArgs, SignalArgs},
    cluster::Cluster,
};
use oxglt_util::{blockstate::BlockState, direction::Direction, pos::BlockPos};

use super::{RedstoneSide, WIRE_BASE, WIRE_COUNT, observer, repeater};

/// The singleton wire block. `shouldSignal` mirrors the mutable field on
/// vanilla's `RedStoneWireBlock` instance; it is cleared while measuring the
/// best *non-wire* neighbor signal so wires do not feed themselves.
pub struct RedstoneWireBlock {
    should_signal: AtomicBool,
}

pub static REDSTONE_WIRE: RedstoneWireBlock = RedstoneWireBlock {
    should_signal: AtomicBool::new(true),
};

/// Decoded wire state. Property order matches vanilla: NORTH, EAST, SOUTH,
/// WEST, POWER (POWER varies fastest).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WireState {
    pub power: u8,
    pub north: RedstoneSide,
    pub east: RedstoneSide,
    pub south: RedstoneSide,
    pub west: RedstoneSide,
}

pub const fn is_wire(state: BlockState) -> bool {
    let raw = state.raw();
    raw >= WIRE_BASE && raw < WIRE_BASE + WIRE_COUNT
}

pub const fn wire_power(state: BlockState) -> u8 {
    ((state.raw() - WIRE_BASE) % 16) as u8
}

/// `state.setValue(POWER, power)`, preserving the connection properties.
pub const fn wire_with_power(state: BlockState, power: u8) -> BlockState {
    let index = state.raw() - WIRE_BASE;
    BlockState::new(WIRE_BASE + (index / 16) * 16 + power as u16)
}

impl WireState {
    pub const fn decode(state: BlockState) -> Self {
        let index = (state.raw() - WIRE_BASE) as u32;
        let power = (index % 16) as u8;
        let sides = index / 16;
        Self {
            power,
            west: RedstoneSide::from_index(sides % 3),
            south: RedstoneSide::from_index((sides / 3) % 3),
            east: RedstoneSide::from_index((sides / 9) % 3),
            north: RedstoneSide::from_index((sides / 27) % 3),
        }
    }

    pub const fn encode(self) -> BlockState {
        let sides = ((self.north.index() * 3 + self.east.index()) * 3 + self.south.index()) * 3
            + self.west.index();
        BlockState::new(WIRE_BASE + (sides * 16 + self.power as u32) as u16)
    }

    /// The connection property for an emission direction.
    pub const fn side(self, direction: Direction) -> RedstoneSide {
        match direction {
            Direction::North => self.north,
            Direction::East => self.east,
            Direction::South => self.south,
            Direction::West => self.west,
            _ => RedstoneSide::None,
        }
    }
}

/// `getWireSignal`: the POWER of a wire state, or 0 for anything else.
const fn wire_signal(state: BlockState) -> i32 {
    if is_wire(state) {
        wire_power(state) as i32
    } else {
        0
    }
}

impl RedstoneWireBlock {
    /// `updatePowerStrength`.
    fn update_power_strength<const N: usize>(
        &self,
        cluster: &mut Cluster<'_, N>,
        pos: BlockPos,
        state: BlockState,
    ) {
        let target = self.calculate_target_strength(cluster, pos);
        if wire_power(state) as i32 != target {
            if cluster.get_block_state(pos) == Some(state) {
                cluster.set_block(pos, wire_with_power(state, target as u8), 2);
            }

            // Vanilla notifies a `HashSet` of `pos` plus its six neighbors; the
            // iteration order there is hash-based. We use a deterministic
            // order (pos, then `Direction.values()`), which yields the same
            // stable signal strengths.
            cluster.update_neighbors_at(pos, state);
            for direction in Direction::ALL {
                cluster.update_neighbors_at(pos.relative(direction), state);
            }
        }
    }

    /// `calculateTargetStrength`: `max(best non-wire signal, best wire signal - 1)`.
    fn calculate_target_strength<const N: usize>(
        &self,
        cluster: &Cluster<'_, N>,
        pos: BlockPos,
    ) -> i32 {
        self.should_signal.store(false, Ordering::Relaxed);
        let best = cluster.get_best_neighbor_signal(pos);
        self.should_signal.store(true, Ordering::Relaxed);

        let mut wire = 0;
        if best < 15 {
            for direction in Direction::HORIZONTAL {
                let neighbor = pos.relative(direction);
                let neighbor_state = cluster.get_block_state(neighbor).unwrap_or(BlockState::AIR);
                wire = wire.max(wire_signal(neighbor_state));

                let above = pos.above();
                let above_state = cluster.get_block_state(above).unwrap_or(BlockState::AIR);
                if cluster.is_redstone_conductor(neighbor, neighbor_state)
                    && !cluster.is_redstone_conductor(above, above_state)
                {
                    let step = cluster
                        .get_block_state(neighbor.above())
                        .unwrap_or(BlockState::AIR);
                    wire = wire.max(wire_signal(step));
                } else if !cluster.is_redstone_conductor(neighbor, neighbor_state) {
                    let step = cluster
                        .get_block_state(neighbor.below())
                        .unwrap_or(BlockState::AIR);
                    wire = wire.max(wire_signal(step));
                }
            }
        }

        best.max(wire - 1)
    }

    /// `getConnectionState`: recompute all four connection properties.
    fn connection_state<const N: usize>(
        &self,
        cluster: &Cluster<'_, N>,
        pos: BlockPos,
        state: BlockState,
    ) -> BlockState {
        let mut wire = WireState::decode(state);
        wire.north = self.wire_connection_state(cluster, pos, Direction::North);
        wire.east = self.wire_connection_state(cluster, pos, Direction::East);
        wire.south = self.wire_connection_state(cluster, pos, Direction::South);
        wire.west = self.wire_connection_state(cluster, pos, Direction::West);
        wire.encode()
    }

    /// `getWireConnectionState`.
    fn wire_connection_state<const N: usize>(
        &self,
        cluster: &Cluster<'_, N>,
        pos: BlockPos,
        direction: Direction,
    ) -> RedstoneSide {
        let neighbor = pos.relative(direction);
        let neighbor_state = cluster.get_block_state(neighbor).unwrap_or(BlockState::AIR);
        let above = pos.above();
        let above_state = cluster.get_block_state(above).unwrap_or(BlockState::AIR);

        if !cluster.is_redstone_conductor(above, above_state) {
            let neighbor_above = cluster
                .get_block_state(neighbor.above())
                .unwrap_or(BlockState::AIR);
            if cluster.is_redstone_conductor(neighbor, neighbor_state)
                && !cluster.is_redstone_conductor(neighbor.above(), neighbor_above)
            {
                return RedstoneSide::Up;
            }
            if self.can_connect_to(cluster, neighbor_state, direction) {
                return RedstoneSide::Side;
            }
        }
        RedstoneSide::None
    }

    /// `canConnectTo`. `direction` points from the wire toward the neighbor.
    fn can_connect_to<const N: usize>(
        &self,
        cluster: &Cluster<'_, N>,
        state: BlockState,
        direction: Direction,
    ) -> bool {
        if is_wire(state) {
            return true;
        }
        if repeater::is_repeater(state) {
            let facing = repeater::repeater_facing(state);
            return facing == direction || facing.opposite() == direction;
        }
        if observer::is_observer(state) {
            return direction == observer::observer_facing(state);
        }
        cluster
            .palette()
            .get(state)
            .is_some_and(|block| block.is_signal_source(state))
    }

    /// `updateNeighborsOfNeighboringWires`.
    fn update_neighbors_of_neighboring_wires<const N: usize>(
        &self,
        cluster: &mut Cluster<'_, N>,
        pos: BlockPos,
    ) {
        for direction in Direction::HORIZONTAL {
            self.check_corner_change_at(cluster, pos.relative(direction));
        }
        for direction in Direction::HORIZONTAL {
            let neighbor = pos.relative(direction);
            let neighbor_state = cluster.get_block_state(neighbor).unwrap_or(BlockState::AIR);
            if cluster.is_redstone_conductor(neighbor, neighbor_state) {
                self.check_corner_change_at(cluster, neighbor.above());
            } else {
                self.check_corner_change_at(cluster, neighbor.below());
            }
        }
    }

    /// `checkCornerChangeAt`.
    fn check_corner_change_at<const N: usize>(&self, cluster: &mut Cluster<'_, N>, pos: BlockPos) {
        let state = cluster.get_block_state(pos).unwrap_or(BlockState::AIR);
        if is_wire(state) {
            cluster.update_neighbors_at(pos, state);
            for direction in Direction::ALL {
                cluster.update_neighbors_at(pos.relative(direction), state);
            }
        }
    }
}

impl<const N: usize> Block<N> for RedstoneWireBlock {
    fn on_place(&self, args: OnPlaceArgs<'_, '_, N>) {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        if is_wire(*args.old_state) {
            return;
        }

        // Vanilla computes connections in `getStateForPlacement`; without a
        // placement context we compute them here on a fresh placement.
        let connected = self.connection_state(cluster, pos, state);
        if connected != state {
            cluster.set_block(pos, connected, 2);
        }
        let current = cluster.get_block_state(pos).unwrap_or(state);
        self.update_power_strength(cluster, pos, current);

        for direction in Direction::VERTICAL {
            cluster.update_neighbors_at(pos.relative(direction), state);
        }
        self.update_neighbors_of_neighboring_wires(cluster, pos);
    }

    fn on_remove(&self, args: OnRemoveArgs<'_, '_, N>) {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        if args.moved_by_piston || is_wire(*args.new_state) {
            return;
        }

        for direction in Direction::ALL {
            cluster.update_neighbors_at(pos.relative(direction), state);
        }
        self.update_power_strength(cluster, pos, state);
        self.update_neighbors_of_neighboring_wires(cluster, pos);
    }

    fn neighbor_changed(&self, args: NeighborChangedArgs<'_, '_, N>) {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;

        if !self.can_survive(CanSurviveArgs {
            cluster,
            state: &state,
            position: &pos,
        }) {
            // `dropBlockAsItem` has no item system to drop into yet.
            cluster.remove_block(pos, false);
            return;
        }

        // Vanilla refreshes connections through shape updates; until a shape
        // system exists we refresh them on neighbor changes, which covers the
        // common cases.
        let connected = self.connection_state(cluster, pos, state);
        if connected != state {
            cluster.set_block(pos, connected, 2);
        }
        let current = cluster.get_block_state(pos).unwrap_or(state);
        self.update_power_strength(cluster, pos, current);
    }

    fn can_survive(&self, args: CanSurviveArgs<'_, N>) -> bool {
        let below = args.position.below();
        let state = args
            .cluster
            .get_block_state(below)
            .unwrap_or(BlockState::AIR);
        // `canSurviveOn`: a sturdy top face (approximated by a redstone
        // conductor) or a hopper. Hoppers arrive later.
        args.cluster.is_redstone_conductor(below, state)
    }

    fn is_signal_source(&self, _state: BlockState) -> bool {
        self.should_signal.load(Ordering::Relaxed)
    }

    fn get_signal(&self, args: SignalArgs<'_, N>) -> i32 {
        if !self.should_signal.load(Ordering::Relaxed) {
            return 0;
        }
        let wire = WireState::decode(*args.state);
        let power = wire.power as i32;
        if power == 0 {
            return 0;
        }
        // `direction` points from the receiver toward this wire. Vertical
        // receivers (above/below) always get full power; horizontal receivers
        // only when the matching connection is not NONE.
        if args.direction.is_vertical() {
            return power;
        }
        if wire.side(args.direction.opposite()) == RedstoneSide::None {
            0
        } else {
            power
        }
    }
}
