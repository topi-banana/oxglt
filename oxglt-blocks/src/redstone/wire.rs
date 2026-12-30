//! Redstone dust (`RedStoneWireBlock`).

use oxglt_core::{
    block::{
        Block, CanSurviveArgs, NeighborChangedArgs, OnPlaceArgs, OnRemoveArgs, PushReaction,
        ShapeArgs, SignalArgs, UpdateIndirectNeighbourShapesArgs, UpdateShapeArgs,
    },
    cluster::Cluster,
};
use oxglt_util::{
    blockstate::BlockState,
    direction::Direction,
    pos::BlockPos,
    shape::{Shapes, VoxelShape},
};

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

/// `isDot`: no horizontal side is connected.
fn is_dot(state: BlockState) -> bool {
    let wire = WireState::decode(state);
    !wire.north.is_connected()
        && !wire.east.is_connected()
        && !wire.south.is_connected()
        && !wire.west.is_connected()
}

/// `defaultBlockState().setValue(POWER, power)`: all sides NONE.
const fn default_wire_state(power: u8) -> WireState {
    WireState {
        power,
        north: RedstoneSide::None,
        east: RedstoneSide::None,
        south: RedstoneSide::None,
        west: RedstoneSide::None,
    }
}

/// `crossState.setValue(POWER, power)`: all sides SIDE.
const fn cross_wire_state(power: u8) -> WireState {
    WireState {
        power,
        north: RedstoneSide::Side,
        east: RedstoneSide::Side,
        south: RedstoneSide::Side,
        west: RedstoneSide::Side,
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

    /// `getConnectionState`: recompute all four connection properties from the
    /// current neighbours. The input state only contributes POWER and whether
    /// it was a dot (`wasDot`), matching vanilla.
    fn connection_state<const N: usize>(
        &self,
        cluster: &Cluster<'_, N>,
        pos: BlockPos,
        state: BlockState,
    ) -> BlockState {
        let was_dot = is_dot(state);
        let power = wire_power(state);
        let mut computed =
            self.get_missing_connections(cluster, default_wire_state(power).encode(), pos);
        if was_dot && is_dot(computed) {
            return computed;
        }

        let wire = WireState::decode(computed);
        let north = wire.north.is_connected();
        let south = wire.south.is_connected();
        let east = wire.east.is_connected();
        let west = wire.west.is_connected();
        let north_south_empty = !north && !south;
        let east_west_empty = !east && !west;

        if !west && north_south_empty {
            computed = wire.with_side(Direction::West, RedstoneSide::Side).encode();
        }
        if !east && north_south_empty {
            computed = WireState::decode(computed)
                .with_side(Direction::East, RedstoneSide::Side)
                .encode();
        }
        if !north && east_west_empty {
            computed = WireState::decode(computed)
                .with_side(Direction::North, RedstoneSide::Side)
                .encode();
        }
        if !south && east_west_empty {
            computed = WireState::decode(computed)
                .with_side(Direction::South, RedstoneSide::Side)
                .encode();
        }
        computed
    }

    /// `getMissingConnections`: fill in every horizontal side that is not yet
    /// connected in `state`.
    fn get_missing_connections<const N: usize>(
        &self,
        cluster: &Cluster<'_, N>,
        state: BlockState,
        pos: BlockPos,
    ) -> BlockState {
        let above = pos.above();
        let above_state = cluster.get_block_state(above).unwrap_or(BlockState::AIR);
        let can_connect_up = !cluster.is_redstone_conductor(above, above_state);
        let mut wire = WireState::decode(state);
        for direction in Direction::HORIZONTAL {
            if !wire.side(direction).is_connected() {
                let connection = self.get_connecting_side_with_can_connect_up(
                    cluster,
                    pos,
                    direction,
                    can_connect_up,
                );
                wire = wire.with_side(direction, connection);
            }
        }
        wire.encode()
    }

    /// `shouldRedstoneWireConnectTo` for the blocks implemented in this crate.
    fn should_connect_to<const N: usize>(
        &self,
        cluster: &Cluster<'_, N>,
        state: BlockState,
        _pos: BlockPos,
        direction: Option<Direction>,
    ) -> bool {
        if is_wire(state) {
            return true;
        }
        if observer::is_observer(state) {
            return direction
                .is_some_and(|direction| direction == observer::observer_facing(state));
        }
        if repeater::is_repeater(state) {
            return direction.is_some_and(|direction| {
                let facing = repeater::repeater_facing(state);
                facing == direction || facing.opposite() == direction
            });
        }
        direction.is_some()
            && cluster
                .palette()
                .get(state)
                .is_some_and(|block| block.is_signal_source(state))
    }

    /// `canSurviveOn`: a sturdy top face (or a hopper, not implemented yet).
    fn can_survive_on<const N: usize>(
        &self,
        cluster: &Cluster<'_, N>,
        pos: BlockPos,
        state: BlockState,
    ) -> bool {
        cluster.is_face_sturdy(pos, state, Direction::Up)
    }

    /// `getConnectingSide(level, pos, direction)`.
    fn get_connecting_side<const N: usize>(
        &self,
        cluster: &Cluster<'_, N>,
        pos: BlockPos,
        direction: Direction,
    ) -> RedstoneSide {
        let above = pos.above();
        let above_state = cluster.get_block_state(above).unwrap_or(BlockState::AIR);
        let can_connect_up = !cluster.is_redstone_conductor(above, above_state);
        self.get_connecting_side_with_can_connect_up(cluster, pos, direction, can_connect_up)
    }

    /// `getConnectingSide(level, pos, direction, canConnectUp)`.
    fn get_connecting_side_with_can_connect_up<const N: usize>(
        &self,
        cluster: &Cluster<'_, N>,
        pos: BlockPos,
        direction: Direction,
        can_connect_up: bool,
    ) -> RedstoneSide {
        let relative_pos = pos.relative(direction);
        let relative_state = cluster
            .get_block_state(relative_pos)
            .unwrap_or(BlockState::AIR);
        if can_connect_up {
            // TrapDoorBlock is not implemented in this crate yet.
            let is_placeable_above = self.can_survive_on(cluster, relative_pos, relative_state);
            if is_placeable_above {
                let above_pos = relative_pos.above();
                let above_state = cluster
                    .get_block_state(above_pos)
                    .unwrap_or(BlockState::AIR);
                if self.should_connect_to(cluster, above_state, above_pos, None) {
                    if cluster.is_face_sturdy(relative_pos, relative_state, direction.opposite()) {
                        return RedstoneSide::Up;
                    }
                    return RedstoneSide::Side;
                }
            }
        }

        let below_pos = relative_pos.below();
        let below_state = cluster
            .get_block_state(below_pos)
            .unwrap_or(BlockState::AIR);
        if !self.should_connect_to(cluster, relative_state, relative_pos, Some(direction))
            && (cluster.is_redstone_conductor(relative_pos, relative_state)
                || !self.should_connect_to(cluster, below_state, below_pos, None))
        {
            RedstoneSide::None
        } else {
            RedstoneSide::Side
        }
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

/// `RedStoneWireBlock#makeShapes`: dot, floor arms and up arms.
pub fn wire_shape(state: BlockState) -> VoxelShape {
    let wire = WireState::decode(state);
    let dot = Shapes::column_px(10.0, 0.0, 1.0);
    let floor_north = Shapes::box_z_px_xy_y(10.0, 0.0, 1.0, 0.0, 8.0);
    let up_north = Shapes::box_z_px_xy(10.0, 16.0, 0.0, 1.0);
    let mut shape = dot;
    for direction in Direction::HORIZONTAL {
        match wire.side(direction) {
            RedstoneSide::None => {}
            RedstoneSide::Side => {
                let floor = Shapes::rotate_horizontal(&floor_north, direction);
                shape = Shapes::or(&shape, &floor);
            }
            RedstoneSide::Up => {
                let floor = Shapes::rotate_horizontal(&floor_north, direction);
                let up = Shapes::rotate_horizontal(&up_north, direction);
                shape = Shapes::or(&shape, &floor);
                shape = Shapes::or(&shape, &up);
            }
        }
    }
    shape
}

impl<const N: usize> Block<N> for RedstoneWireBlock {
    /// `Blocks.REDSTONE_WIRE` uses `.noCollision()`.
    fn has_collision(&self, _state: BlockState) -> bool {
        false
    }

    fn shape(&self, args: ShapeArgs<'_, '_, N>) -> VoxelShape {
        wire_shape(*args.state)
    }

    fn on_place(&self, args: OnPlaceArgs<'_, '_, N>) {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        if is_wire(*args.old_state) {
            return;
        }

        // Vanilla computes connections in `getStateForPlacement` from the
        // cross state (`getStateForPlacement`); without a placement context we
        // compute them here on a fresh placement.
        let cross = cross_wire_state(wire_power(state)).encode();
        let connected = self.connection_state(cluster, pos, cross);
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
                if !self.can_survive_on(cluster, *args.neighbor_pos, *args.neighbor_state) {
                    BlockState::AIR
                } else {
                    state
                }
            }
            Direction::Up => self.connection_state(cluster, pos, state),
            direction => {
                let side_connection = self.get_connecting_side(cluster, pos, direction);
                let current = WireState::decode(state).side(direction);
                if side_connection.is_connected() == current.is_connected() && !is_cross(state) {
                    WireState::decode(state)
                        .with_side(direction, side_connection)
                        .encode()
                } else {
                    let cross = cross_wire_state(wire_power(state))
                        .with_side(direction, side_connection)
                        .encode();
                    self.connection_state(cluster, pos, cross)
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
        if !args.cluster.should_signal() || args.direction == Direction::Down {
            return 0;
        }
        let power = wire_power(*args.state) as i32;
        if power == 0 {
            return 0;
        }
        // `direction` points from the receiver toward this wire. The support
        // below (direction UP) is weakly powered; the block above (direction
        // DOWN) is not; horizontal receivers only when the current connection
        // state points toward them.
        if args.direction == Direction::Up {
            return power;
        }
        let connection_state = self.connection_state(args.cluster, *args.position, *args.state);
        let wire = WireState::decode(connection_state);
        if wire.side(args.direction.opposite()).is_connected() {
            power
        } else {
            0
        }
    }
}
