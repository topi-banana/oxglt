//! Redstone dust (`RedStoneWireBlock`).

use oxglt_core::{
    block::{
        Block, CanSurviveArgs, NeighborChangedArgs, OnPlaceArgs, OnRemoveArgs, PushReaction,
        SignalArgs, UpdateIndirectNeighbourShapesArgs, UpdateShapeArgs,
    },
    cluster::Cluster,
};
use oxglt_util::{blockstate::BlockState, direction::Direction, pos::BlockPos};

use super::{RedstoneSide, WIRE_BASE, WIRE_COUNT, observer, repeater};

/// The singleton wire block. The transient `shouldSignal` flag lives on the
/// `Cluster` (per level) rather than here so concurrent levels do not race on it.
pub struct RedstoneWireBlock;

pub static REDSTONE_WIRE: RedstoneWireBlock = RedstoneWireBlock;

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

    /// `state.setValue(PROPERTY_BY_DIRECTION.get(direction), side)`.
    pub const fn with_side(mut self, direction: Direction, side: RedstoneSide) -> Self {
        match direction {
            Direction::North => self.north = side,
            Direction::East => self.east = side,
            Direction::South => self.south = side,
            Direction::West => self.west = side,
            _ => {}
        }
        self
    }
}

fn is_cross(state: BlockState) -> bool {
    let wire = WireState::decode(state);
    wire.north.is_connected()
        && wire.east.is_connected()
        && wire.south.is_connected()
        && wire.west.is_connected()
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
        cluster.set_should_signal(false);
        let best = cluster.get_best_neighbor_signal(pos);
        cluster.set_should_signal(true);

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

        self.update_power_strength(cluster, pos, state);
    }

    fn update_shape(&self, args: UpdateShapeArgs<'_, '_, N>) -> BlockState {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        match args.direction_to_neighbour {
            Direction::Down => {
                let below = *args.neighbor_pos;
                if cluster.is_face_sturdy(below, *args.neighbor_state, Direction::Up) {
                    state
                } else {
                    BlockState::AIR
                }
            }
            Direction::Up => self.connection_state(cluster, pos, state),
            direction => {
                let side_connection = self.wire_connection_state(cluster, pos, direction);
                let current = WireState::decode(state).side(direction);
                if side_connection.is_connected() == current.is_connected() && !is_cross(state) {
                    WireState::decode(state)
                        .with_side(direction, side_connection)
                        .encode()
                } else {
                    let cross = WireState::decode(state)
                        .with_side(Direction::North, RedstoneSide::Side)
                        .with_side(Direction::East, RedstoneSide::Side)
                        .with_side(Direction::South, RedstoneSide::Side)
                        .with_side(Direction::West, RedstoneSide::Side)
                        .with_side(direction, side_connection);
                    self.connection_state(cluster, pos, cross.encode())
                }
            }
        }
    }

    fn update_indirect_neighbour_shapes(&self, args: UpdateIndirectNeighbourShapesArgs<'_, '_, N>) {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        let flags = args.flags;
        let update_limit = args.update_limit;
        for direction in Direction::HORIZONTAL {
            let connection = WireState::decode(state).side(direction);
            if connection == RedstoneSide::None {
                continue;
            }
            let neighbor_pos = pos.relative(direction);
            let neighbor_state = cluster
                .get_block_state(neighbor_pos)
                .unwrap_or(BlockState::AIR);
            if is_wire(neighbor_state) {
                continue;
            }

            let down_pos = neighbor_pos.below();
            let down_state = cluster.get_block_state(down_pos).unwrap_or(BlockState::AIR);
            if is_wire(down_state) {
                let neighbor_of_wire = down_pos.relative(direction.opposite());
                let neighbor_of_wire_state = cluster
                    .get_block_state(neighbor_of_wire)
                    .unwrap_or(BlockState::AIR);
                cluster.neighbor_shape_changed(
                    direction.opposite(),
                    down_pos,
                    neighbor_of_wire,
                    neighbor_of_wire_state,
                    flags,
                    update_limit,
                );
            }

            let up_pos = neighbor_pos.above();
            let up_state = cluster.get_block_state(up_pos).unwrap_or(BlockState::AIR);
            if is_wire(up_state) {
                let neighbor_of_wire = up_pos.relative(direction.opposite());
                let neighbor_of_wire_state = cluster
                    .get_block_state(neighbor_of_wire)
                    .unwrap_or(BlockState::AIR);
                cluster.neighbor_shape_changed(
                    direction.opposite(),
                    up_pos,
                    neighbor_of_wire,
                    neighbor_of_wire_state,
                    flags,
                    update_limit,
                );
            }
        }
    }

    fn is_redstone_wire(&self, _state: BlockState) -> bool {
        true
    }

    fn can_survive(&self, args: CanSurviveArgs<'_, N>) -> bool {
        let below = args.position.below();
        let state = args
            .cluster
            .get_block_state(below)
            .unwrap_or(BlockState::AIR);
        // `canSurviveOn`: a sturdy top face or a hopper. Hoppers arrive later.
        args.cluster.is_face_sturdy(below, state, Direction::Up)
    }

    fn is_signal_source(&self, _state: BlockState) -> bool {
        true
    }

    fn piston_push_reaction(&self, _state: BlockState) -> PushReaction {
        PushReaction::Destroy
    }

    fn get_signal(&self, args: SignalArgs<'_, N>) -> i32 {
        if !args.cluster.should_signal() {
            return 0;
        }
        let wire = WireState::decode(*args.state);
        let power = wire.power as i32;
        if power == 0 {
            return 0;
        }
        // `direction` points from the receiver toward this wire. The support
        // below (direction UP) is weakly powered; the block above (direction
        // DOWN) is not; horizontal receivers only when the matching connection
        // is not NONE.
        match args.direction {
            Direction::Down => 0,
            Direction::Up => power,
            _ => {
                if wire.side(args.direction.opposite()) == RedstoneSide::None {
                    0
                } else {
                    power
                }
            }
        }
    }
}
