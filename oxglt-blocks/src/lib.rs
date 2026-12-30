#![no_std]

extern crate alloc;

pub mod glass_pane;
pub mod note_block;
pub mod piston;
pub mod redstone;
pub mod tnt;

pub use glass_pane::{
    DEFAULT_GLASS_PANE_STATE, GLASS_PANE, GLASS_PANE_BASE, GLASS_PANE_BLOCK, GLASS_PANE_COUNT,
    GLASS_PANE_DEFAULT_STATE, GLASS_PANE_EXPLOSION_RESISTANCE, GLASS_PANE_INSTRUMENT,
    GLASS_PANE_STATE, GLASS_PANE_STRENGTH, GlassPane, GlassPaneBlock, GlassPaneState,
    IronBarsBlock, attaches_to, connects_to_neighbor, glass_pane_east, glass_pane_north,
    glass_pane_side, glass_pane_south, glass_pane_state, glass_pane_waterlogged, glass_pane_west,
    glass_pane_with_connection, glass_pane_with_east, glass_pane_with_north, glass_pane_with_south,
    glass_pane_with_waterlogged, glass_pane_with_west, is_glass_pane,
};
pub use note_block::{
    DEFAULT_INSTRUMENT, INSTRUMENT_COUNT, NOTE_BLOCK, NOTE_BLOCK_BASE, NOTE_BLOCK_COUNT,
    NOTE_BLOCK_DEFAULT_STATE, NOTE_BLOCK_STATE, NOTE_COUNT, NOTE_VOLUME, NoteBlock,
    NoteBlockInstrument, get_pitch_from_note, is_note_block, note_block_instrument,
    note_block_note, note_block_powered, note_block_state, note_block_with_instrument,
    note_block_with_note, note_block_with_powered,
};
pub use tnt::{
    DEFAULT_EXPLOSION_POWER, DEFAULT_FUSE, DEFAULT_UNSTABLE, PrimedTnt, TNT, TNT_BASE, TNT_BLOCK,
    TNT_BLOCK_BASE, TNT_BLOCK_COUNT, TNT_BLOCK_DEFAULT_STATE, TNT_BLOCK_STATE,
    TNT_BLOCK_UNSTABLE_STATE, TNT_COUNT, TNT_DEFAULT_STATE, TNT_EXPLOSION_POWER,
    TNT_EXPLOSION_RADIUS, TNT_FUSE, TNT_STATE, TNT_UNSTABLE_STATE, Tnt, TntBlock, TntEntity,
    entity_at, explode_at, explode_primed, get_primed_tnt, is_tnt, is_tnt_block, is_tnt_unstable,
    on_caught_fire, on_destroyed_by_explosion, on_destroyed_by_explosion_with_roll,
    player_will_destroy, prime, prime_tnt, primed_tnt_at, tnt_block_state, tnt_block_unstable,
    tnt_block_with_unstable, tnt_entity_at, tnt_state, tnt_unstable, tnt_with_unstable,
    was_exploded, was_exploded_with_roll,
};

/// Alias module matching the `TntBlock` class name.
pub mod tnt_block {
    pub use crate::tnt::*;
}

/// Registers every block implementation in this crate into `palette`.
pub fn register<const N: usize>(palette: &mut oxglt_core::palette::Palette<'_, N>) {
    redstone::register(palette);
    piston::register(palette);
    note_block::register(palette);
    tnt::register(palette);
    glass_pane::register(palette);
}

#[cfg(test)]
mod shape_tests {
    use super::*;
    use crate::{
        piston::{HONEY, SLIME},
        redstone::{
            RedstoneSide,
            comparator::{self, ComparatorMode},
            repeater, torch, wall_torch,
            wire::WireState,
        },
    };
    use alloc::boxed::Box;
    use oxglt_core::{cluster::Cluster, palette::Palette};
    use oxglt_util::{direction::Direction, math::AABB, pos::BlockPos, shape::CollisionContext};

    fn cluster() -> Cluster<'static, 24> {
        let mut palette = Palette::new();
        register(&mut palette);
        let mut cluster = Cluster::new(palette);
        cluster.get_or_create_chunk(oxglt_util::pos::ChunkPos::new(0, 0));
        cluster
    }

    fn assert_aabb(actual: AABB, expected: AABB) {
        assert!(
            (actual.min_x - expected.min_x).abs() < 1.0e-7
                && (actual.min_y - expected.min_y).abs() < 1.0e-7
                && (actual.min_z - expected.min_z).abs() < 1.0e-7
                && (actual.max_x - expected.max_x).abs() < 1.0e-7
                && (actual.max_y - expected.max_y).abs() < 1.0e-7
                && (actual.max_z - expected.max_z).abs() < 1.0e-7,
            "actual={actual:?} expected={expected:?}"
        );
    }

    #[test]
    fn block_shapes_match_vanilla_2641() {
        let cluster = cluster();
        let pos = BlockPos::new(0, 0, 0);
        let context = CollisionContext::empty();

        // Honey has an inset collision shape and the default full visual shape.
        let honey = cluster.get_block_collision_shape(HONEY, pos, context);
        assert_aabb(
            honey.bounds(),
            AABB::new(0.0625, 0.0, 0.0625, 0.9375, 0.9375, 0.9375),
        );
        assert_aabb(
            cluster.get_block_shape(HONEY, pos, context).bounds(),
            AABB::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0),
        );

        // Slime is a full cube.
        assert_aabb(
            cluster
                .get_block_collision_shape(SLIME, pos, context)
                .bounds(),
            AABB::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0),
        );

        // Repeaters/comparators use DiodeBlock's 2/16 high plate.
        let repeater = repeater::repeater_state(Direction::North, 1, false, false);
        let diode_shape = cluster.get_block_collision_shape(repeater, pos, context);
        assert_aabb(
            diode_shape.bounds(),
            AABB::new(0.0, 0.0, 0.0, 1.0, 0.125, 1.0),
        );
        assert_eq!(
            cluster
                .get_block_collision_shape(
                    comparator::comparator_state(
                        Direction::North,
                        ComparatorMode::Compare,
                        false,
                        0,
                    ),
                    pos,
                    context,
                )
                .bounds(),
            diode_shape.bounds()
        );

        // Torches have no collision and their vanilla visual shapes.
        let torch = torch::torch_state(true);
        assert!(
            cluster
                .get_block_collision_shape(torch, pos, context)
                .is_empty()
        );
        assert_aabb(
            cluster.get_block_shape(torch, pos, context).bounds(),
            AABB::new(0.375, 0.0, 0.375, 0.625, 0.625, 0.625),
        );
        let wall_torch = wall_torch::wall_torch_state(Direction::East, true);
        assert!(
            cluster
                .get_block_collision_shape(wall_torch, pos, context)
                .is_empty()
        );
        assert_aabb(
            cluster.get_block_shape(wall_torch, pos, context).bounds(),
            AABB::new(0.0, 0.1875, 0.34375, 0.3125, 0.8125, 0.65625),
        );

        // Redstone wire has no collision.
        let wire = WireState {
            power: 0,
            north: RedstoneSide::None,
            east: RedstoneSide::None,
            south: RedstoneSide::None,
            west: RedstoneSide::None,
        }
        .encode();
        assert!(
            cluster
                .get_block_collision_shape(wire, pos, context)
                .is_empty()
        );
        assert_aabb(
            cluster.get_block_shape(wire, pos, context).bounds(),
            AABB::new(0.1875, 0.0, 0.1875, 0.8125, 0.0625, 0.8125),
        );

        // Glass panes: post plus connected arms, both visual and collision.
        let pane_post = glass_pane_state(false, false, false, false, false);
        assert_aabb(
            cluster
                .get_block_collision_shape(pane_post, pos, context)
                .bounds(),
            AABB::new(0.4375, 0.0, 0.4375, 0.5625, 1.0, 0.5625),
        );
        let pane_north = glass_pane_state(true, false, false, false, false);
        assert_aabb(
            cluster
                .get_block_collision_shape(pane_north, pos, context)
                .bounds(),
            AABB::new(0.4375, 0.0, 0.0, 0.5625, 1.0, 0.5625),
        );
        assert_eq!(
            cluster.get_block_shape(pane_north, pos, context).bounds(),
            cluster
                .get_block_collision_shape(pane_north, pos, context)
                .bounds()
        );

        // Piston bases: retracted is a full cube, extended uses the rotated
        // 4/16 platform shape.
        assert_aabb(
            cluster
                .get_block_collision_shape(
                    piston::piston_state(Direction::East, false, false),
                    pos,
                    context,
                )
                .bounds(),
            AABB::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0),
        );
        let piston_extended = piston::piston_state(Direction::East, true, false);
        assert_aabb(
            cluster
                .get_block_collision_shape(piston_extended, pos, context)
                .bounds(),
            AABB::new(0.0, 0.0, 0.0, 0.75, 1.0, 1.0),
        );

        // Piston heads: short and extended rods for every facing.
        let head_north = piston::head_state(Direction::North, piston::PistonType::Default, false);
        assert_aabb(
            cluster
                .get_block_collision_shape(head_north, pos, context)
                .bounds(),
            AABB::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.25),
        );
        let head_short = piston::head_state(Direction::North, piston::PistonType::Default, true);
        assert_aabb(
            cluster
                .get_block_collision_shape(head_short, pos, context)
                .bounds(),
            AABB::new(0.0, 0.0, 0.0, 1.0, 1.0, 1.0),
        );
        let head_east = piston::head_state(Direction::East, piston::PistonType::Sticky, false);
        assert_aabb(
            cluster
                .get_block_collision_shape(head_east, pos, context)
                .bounds(),
            AABB::new(-0.25, 0.0, 0.0, 1.0, 1.0, 1.0),
        );
        let head_up = piston::head_state(Direction::Up, piston::PistonType::Default, false);
        assert_aabb(
            cluster
                .get_block_collision_shape(head_up, pos, context)
                .bounds(),
            AABB::new(0.0, -0.25, 0.0, 1.0, 1.0, 1.0),
        );
        let head_down = piston::head_state(Direction::Down, piston::PistonType::Default, false);
        assert_aabb(
            cluster
                .get_block_collision_shape(head_down, pos, context)
                .bounds(),
            AABB::new(0.0, 0.0, 0.0, 1.0, 1.25, 1.0),
        );
    }

    #[test]
    fn moving_piston_collision_shape_follows_progress() {
        let mut cluster = cluster();
        let pos = BlockPos::new(2, 2, 2);
        let moving_state = piston::moving_state(Direction::East, piston::PistonType::Default);
        cluster.set_block_state(pos, moving_state).unwrap();
        cluster.add_block_entity(Box::new(piston::moving::PistonMovingBlockEntity::new(
            pos,
            moving_state,
            TNT_DEFAULT_STATE,
            Direction::East,
            true,
            false,
        )));
        let shape = cluster.get_collision_shape(pos, CollisionContext::empty());
        assert_aabb(shape.bounds(), AABB::new(-1.0, 0.0, 0.0, 0.0, 1.0, 1.0));
        let collisions = cluster.get_block_collisions(
            CollisionContext::empty(),
            AABB::new(1.5, 2.5, 2.5, 2.5, 3.5, 3.5),
        );
        assert_eq!(collisions.len(), 1);
        assert_aabb(
            collisions[0].bounds(),
            AABB::new(1.0, 2.0, 2.0, 2.0, 3.0, 3.0),
        );
        assert!(
            cluster
                .get_block_shape(moving_state, pos, CollisionContext::empty())
                .is_empty()
        );
    }
}
