//! Glass pane (`IronBarsBlock` with the `GLASS_PANE` properties), matching
//! Minecraft Java 26.4.1.
//!
//! In 26.4.1 glass panes are an `IronBarsBlock` (`Blocks.GLASS_PANE`), which
//! extends `CrossCollisionBlock`. The block properties are:
//! `instrument(NoteBlockInstrument.HAT)`, `strength(0.3F)`,
//! `sound(BlockSoundSets.GLASS)` and `noOcclusion()`.
//!
//! Properties (vanilla `StateDefinition` order): `NORTH` (2), `EAST` (2),
//! `WEST` (2), `SOUTH` (2), `WATERLOGGED` (2), with the last property varying
//! fastest. A pane connects horizontally to a neighbour when that neighbour
//! either has a sturdy face toward the pane, is another `IronBarsBlock`
//! (another glass pane), or is a wall. Its shape is a thin post plus arms, so
//! no face of the pane is full/sturdy: it cannot support redstone dust,
//! torches, repeaters or comparators, and its collision shape is not a full
//! cube, so it is not a redstone conductor. It still connects to full,
//! non-conducting blocks such as TNT and the block of redstone, because pane
//! attachment checks sturdy faces rather than redstone conduction.
//!
//! Glass panes are transparent to redstone wire's neighbour search: because
//! the pane is not a redstone conductor, wire can still step down past it to a
//! wire below, while the pane itself never relays or emits power. Connection
//! changes propagate through `update_shape`, so an observer watching a pane
//! pulses only when a horizontal neighbour actually changes a connection.

use oxglt_core::{
    block::{
        Block, ConductorArgs, FaceSturdyArgs, NoteBlockInstrument, OnPlaceArgs, PushReaction,
        ShapeArgs, UpdateShapeArgs,
    },
    cluster::Cluster,
    palette::Palette,
};
use oxglt_util::{
    blockstate::BlockState,
    direction::Direction,
    pos::BlockPos,
    shape::{Shapes, VoxelShape},
};

use crate::tnt::{TNT_BASE, TNT_COUNT};

/// State id range for the glass pane, continuing after the TNT range.
pub const GLASS_PANE_BASE: u16 = TNT_BASE + TNT_COUNT;
/// Number of glass pane states: `NORTH`, `EAST`, `WEST`, `SOUTH`, `WATERLOGGED`.
pub const GLASS_PANE_COUNT: u16 = 2 * 2 * 2 * 2 * 2;

/// Default state: no connections and not waterlogged.
pub const GLASS_PANE_STATE: BlockState = BlockState::new(GLASS_PANE_BASE);
pub const GLASS_PANE_DEFAULT_STATE: BlockState = GLASS_PANE_STATE;
pub const DEFAULT_GLASS_PANE_STATE: BlockState = GLASS_PANE_STATE;

/// `Blocks.GLASS_PANE` registers `strength(0.3F)` (destroy time and blast
/// resistance).
pub const GLASS_PANE_STRENGTH: f32 = 0.3;
pub const GLASS_PANE_EXPLOSION_RESISTANCE: f32 = GLASS_PANE_STRENGTH;
/// `Blocks.GLASS_PANE` registers `.instrument(NoteBlockInstrument.HAT)`.
pub const GLASS_PANE_INSTRUMENT: NoteBlockInstrument = NoteBlockInstrument::Hat;

pub struct GlassPaneBlock;

pub static GLASS_PANE: GlassPaneBlock = GlassPaneBlock;
/// Alias matching the `GlassPaneBlock` class name.
pub type GlassPane = GlassPaneBlock;
/// Alias matching the vanilla `IronBarsBlock` class used by `Blocks.GLASS_PANE`.
pub type IronBarsBlock = GlassPaneBlock;
/// Alias matching the `GlassPaneBlock` static name.
pub static GLASS_PANE_BLOCK: GlassPaneBlock = GlassPaneBlock;

/// Decoded glass pane properties, in vanilla `StateDefinition` order:
/// `NORTH, EAST, WEST, SOUTH, WATERLOGGED`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlassPaneState {
    pub north: bool,
    pub east: bool,
    pub south: bool,
    pub west: bool,
    pub waterlogged: bool,
}

impl GlassPaneState {
    pub const DEFAULT: Self = Self {
        north: false,
        east: false,
        south: false,
        west: false,
        waterlogged: false,
    };

    pub const fn decode(state: BlockState) -> Self {
        if !is_glass_pane(state) {
            return Self::DEFAULT;
        }
        let index = state.raw() - GLASS_PANE_BASE;
        Self {
            north: index & 16 != 0,
            east: index & 8 != 0,
            west: index & 4 != 0,
            south: index & 2 != 0,
            waterlogged: index & 1 != 0,
        }
    }

    pub const fn encode(self) -> BlockState {
        BlockState::new(
            GLASS_PANE_BASE
                + self.north as u16 * 16
                + self.east as u16 * 8
                + self.west as u16 * 4
                + self.south as u16 * 2
                + self.waterlogged as u16,
        )
    }

    pub const fn side(self, direction: Direction) -> bool {
        match direction {
            Direction::North => self.north,
            Direction::East => self.east,
            Direction::South => self.south,
            Direction::West => self.west,
            _ => false,
        }
    }

    pub const fn with_side(mut self, direction: Direction, connected: bool) -> Self {
        match direction {
            Direction::North => self.north = connected,
            Direction::East => self.east = connected,
            Direction::South => self.south = connected,
            Direction::West => self.west = connected,
            _ => {}
        }
        self
    }

    pub const fn with_waterlogged(mut self, waterlogged: bool) -> Self {
        self.waterlogged = waterlogged;
        self
    }
}

impl Default for GlassPaneState {
    fn default() -> Self {
        Self::DEFAULT
    }
}

pub const fn is_glass_pane(state: BlockState) -> bool {
    let raw = state.raw();
    raw >= GLASS_PANE_BASE && raw < GLASS_PANE_BASE + GLASS_PANE_COUNT
}

pub const fn glass_pane_north(state: BlockState) -> bool {
    is_glass_pane(state) && (state.raw() - GLASS_PANE_BASE) & 16 != 0
}

pub const fn glass_pane_east(state: BlockState) -> bool {
    is_glass_pane(state) && (state.raw() - GLASS_PANE_BASE) & 8 != 0
}

pub const fn glass_pane_south(state: BlockState) -> bool {
    is_glass_pane(state) && (state.raw() - GLASS_PANE_BASE) & 2 != 0
}

pub const fn glass_pane_west(state: BlockState) -> bool {
    is_glass_pane(state) && (state.raw() - GLASS_PANE_BASE) & 4 != 0
}

pub const fn glass_pane_waterlogged(state: BlockState) -> bool {
    is_glass_pane(state) && (state.raw() - GLASS_PANE_BASE) & 1 != 0
}

/// Whether the pane has an arm toward `direction`. Vertical directions are
/// always `false`; panes never connect vertically through their state.
pub const fn glass_pane_side(state: BlockState, direction: Direction) -> bool {
    if !is_glass_pane(state) {
        return false;
    }
    match direction {
        Direction::North => glass_pane_north(state),
        Direction::East => glass_pane_east(state),
        Direction::South => glass_pane_south(state),
        Direction::West => glass_pane_west(state),
        _ => false,
    }
}

/// Builds a pane state. Arguments follow compass order
/// `(north, east, south, west, waterlogged)`.
pub const fn glass_pane_state(
    north: bool,
    east: bool,
    south: bool,
    west: bool,
    waterlogged: bool,
) -> BlockState {
    GlassPaneState {
        north,
        east,
        south,
        west,
        waterlogged,
    }
    .encode()
}

/// `state.setValue(PROPERTY_BY_DIRECTION.get(direction), connected)` for a
/// horizontal direction, preserving every other property.
pub const fn glass_pane_with_connection(
    state: BlockState,
    direction: Direction,
    connected: bool,
) -> BlockState {
    if !is_glass_pane(state) {
        return state;
    }
    GlassPaneState::decode(state)
        .with_side(direction, connected)
        .encode()
}

pub const fn glass_pane_with_north(state: BlockState, north: bool) -> BlockState {
    glass_pane_with_connection(state, Direction::North, north)
}

pub const fn glass_pane_with_east(state: BlockState, east: bool) -> BlockState {
    glass_pane_with_connection(state, Direction::East, east)
}

pub const fn glass_pane_with_south(state: BlockState, south: bool) -> BlockState {
    glass_pane_with_connection(state, Direction::South, south)
}

pub const fn glass_pane_with_west(state: BlockState, west: bool) -> BlockState {
    glass_pane_with_connection(state, Direction::West, west)
}

pub const fn glass_pane_with_waterlogged(state: BlockState, waterlogged: bool) -> BlockState {
    if !is_glass_pane(state) {
        return state;
    }
    GlassPaneState::decode(state)
        .with_waterlogged(waterlogged)
        .encode()
}

/// Vanilla's pane/bar attachment predicate: a neighbour connects to a pane
/// when its face toward the pane is sturdy, or when the neighbour is itself an
/// `IronBarsBlock` (another pane). Walls also connect in vanilla; walls are
/// not implemented in this crate yet. Vanilla's connection exceptions
/// (leaves, barrier, carved pumpkin, jack o'lantern, melon, pumpkin and
/// shulker boxes) are likewise not registered here yet.
pub const fn attaches_to(neighbor_state: BlockState, neighbor_face_sturdy: bool) -> bool {
    neighbor_face_sturdy || is_glass_pane(neighbor_state)
}

/// Whether a pane at `pos` should have an arm toward `direction` given the
/// current world. Only horizontal directions can have arms.
pub fn connects_to_neighbor<const N: usize>(
    cluster: &Cluster<'_, N>,
    pos: BlockPos,
    direction: Direction,
) -> bool {
    if !direction.is_horizontal() {
        return false;
    }
    let neighbor_pos = pos.relative(direction);
    let neighbor_state = cluster
        .get_block_state(neighbor_pos)
        .unwrap_or(BlockState::AIR);
    let face_sturdy = cluster.is_face_sturdy(neighbor_pos, neighbor_state, direction.opposite());
    attaches_to(neighbor_state, face_sturdy)
}

/// Registers the glass pane state range.
pub fn register<const N: usize>(palette: &mut Palette<'_, N>) {
    for i in 0..GLASS_PANE_COUNT {
        palette.register(BlockState::new(GLASS_PANE_BASE + i), &GLASS_PANE);
    }
}

/// `CrossCollisionBlock#makeShapes` for `IronBarsBlock(2, 16, 2, 16, 16)`.
pub fn glass_pane_shape(state: BlockState) -> VoxelShape {
    let mut shape = Shapes::column_px(2.0, 0.0, 16.0);
    if glass_pane_north(state) {
        shape = Shapes::or(&shape, &Shapes::box_px(7.0, 0.0, 0.0, 9.0, 16.0, 8.0));
    }
    if glass_pane_east(state) {
        shape = Shapes::or(&shape, &Shapes::box_px(8.0, 0.0, 7.0, 16.0, 16.0, 9.0));
    }
    if glass_pane_south(state) {
        shape = Shapes::or(&shape, &Shapes::box_px(7.0, 0.0, 8.0, 9.0, 16.0, 16.0));
    }
    if glass_pane_west(state) {
        shape = Shapes::or(&shape, &Shapes::box_px(0.0, 0.0, 7.0, 8.0, 16.0, 9.0));
    }
    shape
}

impl<const N: usize> Block<N> for GlassPaneBlock {
    fn shape(&self, args: ShapeArgs<'_, '_, N>) -> VoxelShape {
        glass_pane_shape(*args.state)
    }

    fn collision_shape(&self, args: ShapeArgs<'_, '_, N>) -> VoxelShape {
        glass_pane_shape(*args.state)
    }

    fn on_place(&self, args: OnPlaceArgs<'_, '_, N>) {
        let cluster = args.cluster;
        let pos = *args.position;
        let state = *args.state;
        // The engine runs `on_place` for same-block state changes too; vanilla
        // only computes connections through `getStateForPlacement` on a fresh
        // placement and has no `onPlace` override.
        if is_glass_pane(*args.old_state) {
            return;
        }

        let mut new_state = state;
        for direction in Direction::HORIZONTAL {
            let connected = connects_to_neighbor(cluster, pos, direction);
            new_state = glass_pane_with_connection(new_state, direction, connected);
        }
        if new_state != state {
            cluster.set_block(pos, new_state, 2);
        }
    }

    fn update_shape(&self, args: UpdateShapeArgs<'_, '_, N>) -> BlockState {
        let state = *args.state;
        let direction = args.direction_to_neighbour;
        if !direction.is_horizontal() {
            // Vanilla schedules a water tick when WATERLOGGED, then delegates
            // vertical updates to BlockBehaviour#updateShape, which keeps the
            // state unchanged. There is no fluid system in this crate yet.
            return state;
        }
        let face_sturdy = args.cluster.is_face_sturdy(
            *args.neighbor_pos,
            *args.neighbor_state,
            direction.opposite(),
        );
        let connected = attaches_to(*args.neighbor_state, face_sturdy);
        glass_pane_with_connection(state, direction, connected)
    }

    /// `noOcclusion()` leaves the default conductor predicate
    /// (`isCollisionShapeFullBlock`), and the pane's collision shape is a thin
    /// cross, so it never conducts redstone.
    fn is_redstone_conductor(&self, _args: ConductorArgs<'_, N>) -> bool {
        false
    }

    /// `SupportType.FULL` checks that a whole face of the block support shape
    /// is full. A pane's post and arms are only 2/16 wide, so no face is full
    /// in any direction.
    fn is_face_sturdy(&self, _args: FaceSturdyArgs<'_, N>) -> bool {
        false
    }

    /// Glass panes are pushable and pullable like vanilla's default
    /// `PushReaction.PUSH_PULL`.
    fn piston_push_reaction(&self, _state: BlockState) -> PushReaction {
        PushReaction::Normal
    }

    /// `Blocks.GLASS_PANE` uses `.strength(0.3F)`.
    fn explosion_resistance(&self, _state: BlockState) -> f32 {
        GLASS_PANE_EXPLOSION_RESISTANCE
    }

    /// `Blocks.GLASS_PANE` uses `.instrument(NoteBlockInstrument.HAT)`.
    fn instrument(&self, _state: BlockState) -> NoteBlockInstrument {
        GLASS_PANE_INSTRUMENT
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        note_block::{
            NOTE_BLOCK_DEFAULT_STATE, NoteBlockInstrument, note_block_instrument, note_block_state,
        },
        piston::{is_piston_base, is_piston_head, piston_extended, piston_state},
        redstone::{
            REDSTONE_BLOCK_STATE, RedstoneSide, comparator,
            observer::{observer_powered, observer_state},
            repeater::repeater_state,
            torch::torch_state,
            wire::{self, WireState, wire_power},
        },
        tnt::{TNT_DEFAULT_STATE, is_tnt},
    };
    use oxglt_core::{
        block::{Block, ConductorArgs, FaceSturdyArgs, PushReaction},
        cluster::Cluster,
        palette::Palette,
    };
    use oxglt_util::{direction::Direction, pos::BlockPos};

    /// A full solid cube: a redstone conductor used as support/power target
    /// and a sturdy neighbour for pane connections.
    struct SolidBlock;
    static SOLID_BLOCK: SolidBlock = SolidBlock;
    impl<const N: usize> Block<N> for SolidBlock {
        fn is_redstone_conductor(&self, _args: ConductorArgs<'_, N>) -> bool {
            true
        }
    }
    const SOLID: BlockState = BlockState::new(2000);

    /// A full cube that is sturdy but not a redstone conductor, like glass.
    struct SturdyNonConductor;
    static STURDY_NON_CONDUCTOR: SturdyNonConductor = SturdyNonConductor;
    impl<const N: usize> Block<N> for SturdyNonConductor {
        fn is_redstone_conductor(&self, _args: ConductorArgs<'_, N>) -> bool {
            false
        }

        fn is_face_sturdy(&self, _args: FaceSturdyArgs<'_, N>) -> bool {
            true
        }
    }
    const STURDY: BlockState = BlockState::new(2001);

    /// Only the top face is sturdy; horizontal faces are not.
    struct TopOnlySturdy;
    static TOP_ONLY_STURDY: TopOnlySturdy = TopOnlySturdy;
    impl<const N: usize> Block<N> for TopOnlySturdy {
        fn is_redstone_conductor(&self, _args: ConductorArgs<'_, N>) -> bool {
            false
        }

        fn is_face_sturdy(&self, args: FaceSturdyArgs<'_, N>) -> bool {
            args.direction == Direction::Up
        }
    }
    const TOP_STURDY: BlockState = BlockState::new(2002);

    /// No sturdy faces and not a conductor.
    struct NonSturdy;
    static NON_STURDY: NonSturdy = NonSturdy;
    impl<const N: usize> Block<N> for NonSturdy {}
    const NON_STURDY_STATE: BlockState = BlockState::new(2003);

    /// Basedrum instrument block for checking that a pane above a note block
    /// does not override the instrument from below.
    struct BasedrumBlock;
    static BASEDRUM_BLOCK: BasedrumBlock = BasedrumBlock;
    impl<const N: usize> Block<N> for BasedrumBlock {
        fn is_redstone_conductor(&self, _args: ConductorArgs<'_, N>) -> bool {
            true
        }

        fn instrument(&self, _state: BlockState) -> NoteBlockInstrument {
            NoteBlockInstrument::Basedrum
        }
    }
    const BASEDRUM: BlockState = BlockState::new(2004);

    const DEFAULT_WIRE: BlockState = WireState {
        power: 0,
        north: RedstoneSide::None,
        east: RedstoneSide::None,
        south: RedstoneSide::None,
        west: RedstoneSide::None,
    }
    .encode();

    fn cluster() -> Cluster<'static, 24> {
        let mut palette = Palette::new();
        crate::register(&mut palette);
        palette.register(SOLID, &SOLID_BLOCK);
        palette.register(STURDY, &STURDY_NON_CONDUCTOR);
        palette.register(TOP_STURDY, &TOP_ONLY_STURDY);
        palette.register(NON_STURDY_STATE, &NON_STURDY);
        palette.register(BASEDRUM, &BASEDRUM_BLOCK);
        Cluster::new(palette)
    }

    fn pos(x: i32, y: i32, z: i32) -> BlockPos {
        BlockPos::new(x, y, z)
    }

    fn at<const N: usize>(cluster: &Cluster<'_, N>, p: BlockPos) -> BlockState {
        cluster.get_block_state(p).unwrap_or(BlockState::AIR)
    }

    #[test]
    fn state_layout_round_trips_in_vanilla_property_order() {
        assert_eq!(GLASS_PANE_COUNT, 32);
        assert!(is_glass_pane(GLASS_PANE_DEFAULT_STATE));
        assert_eq!(GlassPaneState::DEFAULT.encode(), GLASS_PANE_DEFAULT_STATE);

        for north in [false, true] {
            for east in [false, true] {
                for west in [false, true] {
                    for south in [false, true] {
                        for waterlogged in [false, true] {
                            let expected_offset = north as u16 * 16
                                + east as u16 * 8
                                + west as u16 * 4
                                + south as u16 * 2
                                + waterlogged as u16;
                            let state = glass_pane_state(north, east, south, west, waterlogged);
                            assert_eq!(state.raw(), GLASS_PANE_BASE + expected_offset);
                            assert!(is_glass_pane(state));
                            assert_eq!(glass_pane_north(state), north);
                            assert_eq!(glass_pane_east(state), east);
                            assert_eq!(glass_pane_south(state), south);
                            assert_eq!(glass_pane_west(state), west);
                            assert_eq!(glass_pane_waterlogged(state), waterlogged);

                            let decoded = GlassPaneState::decode(state);
                            assert_eq!(decoded.north, north);
                            assert_eq!(decoded.east, east);
                            assert_eq!(decoded.south, south);
                            assert_eq!(decoded.west, west);
                            assert_eq!(decoded.waterlogged, waterlogged);
                            assert_eq!(decoded.encode(), state);
                        }
                    }
                }
            }
        }

        // Non-horizontal directions never carry a connection property.
        let all = glass_pane_state(true, true, true, true, true);
        assert!(!glass_pane_side(all, Direction::Up));
        assert!(!glass_pane_side(all, Direction::Down));
        assert_eq!(glass_pane_with_connection(all, Direction::Up, false), all);

        // Helpers preserve the unrelated properties.
        let with_west = glass_pane_with_waterlogged(
            glass_pane_with_west(glass_pane_with_north(GLASS_PANE_DEFAULT_STATE, true), true),
            true,
        );
        assert_eq!(
            with_west,
            GlassPaneState {
                north: true,
                east: false,
                south: false,
                west: true,
                waterlogged: true,
            }
            .encode()
        );
        assert_eq!(glass_pane_with_waterlogged(with_west, false).raw() % 2, 0);
        // Non-pane states are left untouched by the setters/accessors.
        assert!(!is_glass_pane(SOLID));
        assert_eq!(
            glass_pane_with_connection(SOLID, Direction::North, true),
            SOLID
        );
        assert!(!glass_pane_north(SOLID));
        assert!(!glass_pane_side(SOLID, Direction::North));
    }

    #[test]
    fn block_properties_match_vanilla_glass_pane() {
        let mut c = cluster();
        c.set_block(pos(0, 0, 0), GLASS_PANE_DEFAULT_STATE, 3);
        let state = at(&c, pos(0, 0, 0));
        let block = c.palette().get(state).unwrap();

        assert!(!block.is_redstone_conductor(ConductorArgs {
            cluster: &c,
            state: &state,
            position: &pos(0, 0, 0),
        }));
        assert!(!c.is_redstone_conductor(pos(0, 0, 0), state));
        for direction in Direction::ALL {
            assert!(
                !c.is_face_sturdy(pos(0, 0, 0), state, direction),
                "pane face {direction:?} must not be sturdy"
            );
        }
        assert!(!block.is_signal_source(state));
        for direction in Direction::ALL {
            assert_eq!(
                block.get_signal(oxglt_core::block::SignalArgs {
                    cluster: &c,
                    state: &state,
                    position: &pos(0, 0, 0),
                    direction,
                }),
                0
            );
            assert_eq!(c.get_signal(pos(0, 0, 0), direction), 0);
            assert_eq!(c.get_direct_signal(pos(0, 0, 0), direction), 0);
        }
        assert_eq!(block.piston_push_reaction(state), PushReaction::Normal);
        assert_eq!(block.explosion_resistance(state), 0.3);
        assert!(block.drop_from_explosion(state));
        assert_eq!(block.instrument(state), NoteBlockInstrument::Hat);
        assert!(!block.has_block_entity(state));
    }

    #[test]
    fn connections_follow_sturdy_faces_and_same_type_panes() {
        let mut c = cluster();
        let center = pos(0, 2, 0);
        // North (z-1) and east (x+1) exist before the pane is placed.
        c.set_block(pos(0, 2, -1), SOLID, 3);
        c.set_block(pos(1, 2, 0), SOLID, 3);
        c.set_block(center, GLASS_PANE_DEFAULT_STATE, 3);
        let state = at(&c, center);
        assert_eq!(
            GlassPaneState::decode(state),
            GlassPaneState {
                north: true,
                east: true,
                south: false,
                west: false,
                waterlogged: false,
            }
        );

        // Adding and removing a horizontal neighbour updates only that side.
        c.set_block(pos(-1, 2, 0), SOLID, 3);
        assert!(glass_pane_west(at(&c, center)));
        c.set_block(pos(0, 2, -1), BlockState::AIR, 3);
        let state = at(&c, center);
        assert!(!glass_pane_north(state));
        assert!(glass_pane_east(state));
        assert!(glass_pane_west(state));

        // Another pane always attaches, even though its faces are not sturdy.
        let north_pane = pos(0, 2, -1);
        c.set_block(north_pane, GLASS_PANE_DEFAULT_STATE, 3);
        assert!(glass_pane_south(at(&c, north_pane)));
        assert!(glass_pane_north(at(&c, center)));
        // Vertical stacking does not set any horizontal connection.
        c.set_block(pos(1, 3, 0), GLASS_PANE_DEFAULT_STATE, 3);
        let upper = at(&c, pos(1, 3, 0));
        assert_eq!(GlassPaneState::decode(upper), GlassPaneState::DEFAULT);

        // Removing the adjacent pane clears the arm on both sides.
        c.set_block(north_pane, BlockState::AIR, 3);
        assert!(!glass_pane_north(at(&c, center)));
        assert!(!glass_pane_south(at(&c, north_pane)));
    }

    #[test]
    fn connection_uses_the_neighbour_face_pointing_at_the_pane() {
        let mut c = cluster();
        let center = pos(0, 2, 0);
        c.set_block(center, GLASS_PANE_DEFAULT_STATE, 3);

        // A block whose only sturdy face is UP must not connect to a side pane
        // (its south/west/north/east face is what a side pane asks about).
        c.set_block(pos(0, 2, 1), TOP_STURDY, 3);
        assert!(!glass_pane_south(at(&c, center)));
        // A genuinely non-sturdy block does not connect either.
        c.set_block(pos(1, 2, 0), NON_STURDY_STATE, 3);
        assert!(!glass_pane_east(at(&c, center)));
        // A full sturdy non-conductor does connect: attachments depend on
        // sturdy faces, not redstone conduction.
        c.set_block(pos(-1, 2, 0), STURDY, 3);
        assert!(glass_pane_west(at(&c, center)));
        // Full non-conducting vanilla blocks also connect (TNT is sturdy).
        c.set_block(pos(0, 2, -1), TNT_DEFAULT_STATE, 3);
        assert!(glass_pane_north(at(&c, center)));
        // An observer has a full-cube support shape even though it is not a
        // redstone conductor.
        c.set_block(pos(4, 2, 0), GLASS_PANE_DEFAULT_STATE, 3);
        c.set_block(pos(5, 2, 0), observer_state(Direction::North, false), 3);
        assert!(glass_pane_east(at(&c, pos(4, 2, 0))));
        assert!(!c.is_redstone_conductor(pos(5, 2, 0), at(&c, pos(5, 2, 0))));

        // A pane does not depend on anything below it for survival.
        c.set_block(pos(8, 5, 0), GLASS_PANE_DEFAULT_STATE, 3);
        assert!(is_glass_pane(at(&c, pos(8, 5, 0))));
    }

    #[test]
    fn waterlogged_and_same_block_state_changes_preserve_explicit_properties() {
        let mut c = cluster();
        let center = pos(0, 2, 0);
        c.set_block(pos(0, 2, -1), SOLID, 3);
        let waterlogged = GlassPaneState {
            waterlogged: true,
            ..GlassPaneState::DEFAULT
        }
        .encode();
        c.set_block(center, waterlogged, 3);
        let state = at(&c, center);
        assert!(glass_pane_north(state));
        assert!(glass_pane_waterlogged(state));

        // Removing the neighbour keeps WATERLOGGED=true.
        c.set_block(pos(0, 2, -1), BlockState::AIR, 3);
        let state = at(&c, center);
        assert!(!glass_pane_north(state));
        assert!(glass_pane_waterlogged(state));

        // A same-block state write must not rerun placement connection logic.
        c.set_block(pos(1, 2, 0), SOLID, 3);
        c.set_block(center, glass_pane_with_waterlogged(state, false), 3);
        let state = at(&c, center);
        assert!(
            !glass_pane_east(state),
            "onPlace does not rerun for state changes"
        );
        assert!(!glass_pane_waterlogged(state));

        // Vertical shape updates keep the state, including WATERLOGGED.
        let with_wl = glass_pane_with_waterlogged(state, true);
        c.set_block(center, with_wl, 3);
        c.set_block(pos(0, 3, 0), SOLID, 3);
        assert_eq!(
            at(&c, center),
            glass_pane_with_connection(with_wl, Direction::East, false)
        );
    }

    #[test]
    fn pane_cannot_support_redstone_components() {
        let support = pos(0, 0, 0);
        let components = [
            ("wire", DEFAULT_WIRE),
            ("torch", torch_state(true)),
            (
                "repeater",
                repeater_state(Direction::North, 1, false, false),
            ),
            (
                "comparator",
                comparator::comparator_state(
                    Direction::North,
                    comparator::ComparatorMode::Compare,
                    false,
                    0,
                ),
            ),
        ];

        for (name, component) in components {
            let mut c = cluster();
            let above = pos(0, 1, 0);
            c.set_block(support, SOLID, 3);
            c.set_block(above, component, 3);
            let placed = at(&c, above);
            assert_ne!(placed, BlockState::AIR, "{name} should start supported");
            assert!(
                c.palette().get(placed).is_some(),
                "{name} should be a registered block"
            );

            // Replacing the floor with a pane destroys the component above.
            c.set_block(support, GLASS_PANE_DEFAULT_STATE, 3);
            assert_eq!(
                at(&c, above),
                BlockState::AIR,
                "{name} must not survive on a glass pane"
            );
        }

        // A sturdy non-conducting full block (glass-like) still supports wire.
        let mut c = cluster();
        c.set_block(pos(0, 0, 0), STURDY, 3);
        c.set_block(pos(0, 1, 0), DEFAULT_WIRE, 3);
        assert!(wire::is_wire(at(&c, pos(0, 1, 0))));
        // And that full block connects to a horizontally adjacent pane.
        c.set_block(pos(1, 0, 0), GLASS_PANE_DEFAULT_STATE, 3);
        assert!(glass_pane_west(at(&c, pos(1, 0, 0))));
    }

    #[test]
    fn pane_is_not_a_redstone_conductor_for_torch_power() {
        let mut c = cluster();
        let torch_pos = pos(0, 2, 0);
        let pane_pos = pos(0, 3, 0);
        let wire_pos = pos(1, 3, 0);
        c.set_block(pos(0, 1, 0), SOLID, 3);
        c.set_block(torch_pos, torch_state(true), 3);
        c.set_block(pos(1, 2, 0), STURDY, 3);
        c.set_block(wire_pos, DEFAULT_WIRE, 3);
        c.set_block(pane_pos, GLASS_PANE_DEFAULT_STATE, 3);

        // The torch directly powers the pane position, but a non-conductor
        // cannot relay that direct signal to the wire beside it.
        assert_eq!(
            c.get_direct_signal(torch_pos, Direction::Down),
            15,
            "torch supplies direct signal to the block above"
        );
        let pane_state = at(&c, pane_pos);
        assert!(!c.is_redstone_conductor(pane_pos, pane_state));
        assert_eq!(c.get_signal(pane_pos, Direction::Down), 0);
        assert_eq!(c.get_signal(pane_pos, Direction::West), 0);
        assert_eq!(wire_power(at(&c, wire_pos)), 0);

        // With a solid conductor in the pane's place the setup powers the wire.
        c.set_block(pane_pos, SOLID, 3);
        assert_eq!(wire_power(at(&c, wire_pos)), 15);
    }

    #[test]
    fn wire_steps_down_past_a_pane_but_not_through_a_conductor() {
        let mut c = cluster();
        // Torch -> wire at (0,5,0) = 15. At (1,5,0) is a pane; a wire sits
        // directly below it at (1,4,0), diagonally below the first wire.
        c.set_block(pos(-1, 4, 0), SOLID, 3);
        c.set_block(pos(0, 4, 0), SOLID, 3);
        c.set_block(pos(-1, 5, 0), torch_state(true), 3);
        c.set_block(pos(0, 5, 0), DEFAULT_WIRE, 3);
        c.set_block(pos(1, 3, 0), SOLID, 3);
        c.set_block(pos(1, 4, 0), DEFAULT_WIRE, 3);
        c.set_block(pos(1, 5, 0), GLASS_PANE_DEFAULT_STATE, 3);

        assert_eq!(wire_power(at(&c, pos(0, 5, 0))), 15);
        assert_eq!(wire_power(at(&c, pos(1, 4, 0))), 14);
        let upper = WireState::decode(at(&c, pos(0, 5, 0)));
        assert_eq!(upper.east, RedstoneSide::Side);

        // A solid conductor instead of the pane blocks the diagonal step.
        c.set_block(pos(1, 5, 0), SOLID, 3);
        assert_eq!(wire_power(at(&c, pos(0, 5, 0))), 15);
        assert_eq!(wire_power(at(&c, pos(1, 4, 0))), 0);
    }

    #[test]
    fn pane_blocks_redstone_from_priming_tnt_across_it() {
        let mut c = cluster();
        let torch_pos = pos(0, 2, 0);
        let pane_pos = pos(0, 3, 0);
        let tnt_pos = pos(1, 3, 0);
        c.set_block(pos(0, 1, 0), SOLID, 3);
        c.set_block(torch_pos, torch_state(true), 3);
        c.set_block(pane_pos, GLASS_PANE_DEFAULT_STATE, 3);
        c.set_block(tnt_pos, TNT_DEFAULT_STATE, 3);

        assert!(is_tnt(at(&c, tnt_pos)));
        assert_eq!(c.entity_count(), 0);
        // Pane attaches to the sturdy TNT face, but does not conduct the
        // torch's power into the TNT.
        assert!(glass_pane_east(at(&c, pane_pos)));
        assert_eq!(c.get_signal(tnt_pos, Direction::West), 0);

        // Replacing the pane with a conductor powers and primes the TNT.
        c.set_block(pane_pos, SOLID, 3);
        assert_eq!(at(&c, tnt_pos), BlockState::AIR);
        assert_eq!(c.entity_count(), 1);
    }

    fn settle_off<const N: usize>(c: &mut Cluster<'_, N>, observer_pos: BlockPos) {
        for _ in 0..8 {
            c.tick();
            if !observer_powered(at(c, observer_pos)) {
                // Give any already-scheduled turn-off a chance to run.
                c.tick();
                if !observer_powered(at(c, observer_pos)) {
                    return;
                }
            }
        }
    }

    fn saw_pulse<const N: usize>(
        c: &mut Cluster<'_, N>,
        observer_pos: BlockPos,
        ticks: usize,
    ) -> bool {
        let mut seen = false;
        for _ in 0..ticks {
            c.tick();
            seen |= observer_powered(at(c, observer_pos));
        }
        seen
    }

    #[test]
    fn observer_watching_a_pane_pulses_only_for_connection_changes() {
        let mut c = cluster();
        let pane = pos(0, 4, 0);
        let observer = pos(-1, 4, 0);
        c.set_block(pane, GLASS_PANE_DEFAULT_STATE, 3);
        c.set_block(observer, observer_state(Direction::East, false), 3);

        // Placing the observer makes the pane connect west to it, which the
        // observer sees as a front-block change.
        assert!(glass_pane_west(at(&c, pane)));
        assert!(saw_pulse(&mut c, observer, 4));
        settle_off(&mut c, observer);
        assert!(!observer_powered(at(&c, observer)));

        // An east solid changes false -> true: one pulse.
        c.set_block(pos(1, 4, 0), SOLID, 3);
        assert!(glass_pane_east(at(&c, pane)));
        assert!(saw_pulse(&mut c, observer, 4));
        settle_off(&mut c, observer);
        assert!(!observer_powered(at(&c, observer)));

        // A vertical neighbour does not change the pane state: no pulse.
        c.set_block(pos(0, 5, 0), SOLID, 3);
        assert!(!saw_pulse(&mut c, observer, 6));
        assert!(!observer_powered(at(&c, observer)));

        // A non-sturdy horizontal neighbour does not add an arm: no pulse.
        c.set_block(pos(0, 4, 1), torch_state(true), 3);
        assert!(!glass_pane_south(at(&c, pane)));
        assert!(!saw_pulse(&mut c, observer, 6));

        // Replacing that torch with a sturdy block does add the arm: pulse.
        c.set_block(pos(0, 4, 1), SOLID, 3);
        assert!(glass_pane_south(at(&c, pane)));
        assert!(saw_pulse(&mut c, observer, 4));
        settle_off(&mut c, observer);

        // Replacing a sturdy neighbour with another pane keeps the arm true,
        // so the pane state does not change and the observer does not pulse.
        c.set_block(pos(1, 4, 0), GLASS_PANE_DEFAULT_STATE, 3);
        assert!(glass_pane_east(at(&c, pane)));
        assert!(!saw_pulse(&mut c, observer, 6));

        // Removing it clears the arm and pulses once more.
        c.set_block(pos(1, 4, 0), BlockState::AIR, 3);
        assert!(!glass_pane_east(at(&c, pane)));
        assert!(saw_pulse(&mut c, observer, 4));
        settle_off(&mut c, observer);
    }

    #[test]
    fn note_block_instrument_uses_hat_from_pane_below() {
        let mut c = cluster();
        let pane = pos(0, 1, 0);
        let note = pos(0, 2, 0);
        c.set_block(pane, GLASS_PANE_DEFAULT_STATE, 3);
        c.set_block(note, NOTE_BLOCK_DEFAULT_STATE, 3);
        assert_eq!(c.instrument_at(pane), NoteBlockInstrument::Hat);
        assert_eq!(
            note_block_instrument(at(&c, note)),
            NoteBlockInstrument::Hat
        );

        // A pane above a note block does not override the instrument from
        // below, because HAT is tunable.
        let mut c = cluster();
        c.set_block(pos(0, 0, 0), BASEDRUM, 3);
        c.set_block(pos(0, 1, 0), NOTE_BLOCK_DEFAULT_STATE, 3);
        c.set_block(pos(0, 2, 0), GLASS_PANE_DEFAULT_STATE, 3);
        assert_eq!(
            note_block_instrument(at(&c, pos(0, 1, 0))),
            NoteBlockInstrument::Basedrum
        );
        // Also check explicit note state survival through placement updates.
        let state = note_block_state(NoteBlockInstrument::Harp, false, 12);
        c.set_block(pos(2, 1, 0), state, 3);
        assert_eq!(at(&c, pos(2, 1, 0)), state);
    }

    #[test]
    fn sticky_piston_pushes_and_pulls_pane_and_recomputes_connections() {
        let mut c = cluster();
        for x in -2..=0 {
            c.set_block(pos(x, 1, 0), SOLID, 3);
        }
        c.set_block(pos(0, 2, 0), piston_state(Direction::East, false, true), 3);
        c.set_block(pos(1, 2, 0), GLASS_PANE_DEFAULT_STATE, 3);
        // When pushed to x=2 the pane lands next to this solid block.
        c.set_block(pos(3, 2, 0), SOLID, 3);

        // Torch west of the piston powers it.
        c.set_block(pos(-1, 2, 0), torch_state(true), 3);
        for _ in 0..3 {
            c.tick();
        }
        assert!(piston_extended(at(&c, pos(0, 2, 0))));
        assert!(is_piston_head(at(&c, pos(1, 2, 0))));
        let moved = at(&c, pos(2, 2, 0));
        assert!(is_glass_pane(moved));
        assert!(
            glass_pane_east(moved),
            "pane recomputes east arm on landing"
        );
        assert!(!glass_pane_west(moved));
        assert!(!glass_pane_north(moved));
        assert!(!glass_pane_south(moved));

        // Removing power retracts the sticky piston and pulls the pane back
        // beside the now-retracted piston base (a sturdy west neighbour).
        c.set_block(pos(-1, 2, 0), BlockState::AIR, 3);
        for _ in 0..3 {
            c.tick();
        }
        assert!(is_piston_base(at(&c, pos(0, 2, 0))));
        assert!(!piston_extended(at(&c, pos(0, 2, 0))));
        let pulled = at(&c, pos(1, 2, 0));
        assert!(is_glass_pane(pulled));
        assert!(glass_pane_west(pulled));
        assert!(!glass_pane_east(pulled));
        assert_eq!(at(&c, pos(2, 2, 0)), BlockState::AIR);
        assert_eq!(at(&c, pos(3, 2, 0)), SOLID);
    }

    #[test]
    fn pane_does_not_affect_redstone_block_or_wire_signal_strength() {
        let mut c = cluster();
        // Redstone block - pane - wire: the wire must stay unpowered and not
        // connect to the pane, even though the pane attaches to the redstone
        // block's sturdy face.
        let rb = pos(0, 2, 0);
        let pane = pos(1, 2, 0);
        let wire = pos(2, 2, 0);
        c.set_block(pos(2, 1, 0), SOLID, 3);
        c.set_block(rb, REDSTONE_BLOCK_STATE, 3);
        c.set_block(wire, DEFAULT_WIRE, 3);
        c.set_block(pane, GLASS_PANE_DEFAULT_STATE, 3);

        let pane_state = at(&c, pane);
        assert!(glass_pane_west(pane_state));
        assert!(!c.is_redstone_conductor(pane, pane_state));
        assert_eq!(wire_power(at(&c, wire)), 0);
        assert_eq!(c.get_signal(pane, Direction::East), 0);

        // Torch feeding a wire next to pane's other side still behaves; the
        // pane never becomes a signal source.
        assert!(
            !c.palette()
                .get(pane_state)
                .unwrap()
                .is_signal_source(pane_state)
        );
        assert_eq!(c.get_signal(pane, Direction::East), 0);
        assert_eq!(c.get_signal(pane, Direction::West), 0);
    }
}
