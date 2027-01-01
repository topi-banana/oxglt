//! Desert pyramid and jungle temple pieces.

use crate::blocks;
use crate::feature::region::{FeatureRegion, Pos};
use crate::math::{LegacyRandom, RandomSource};

use super::bbox::BBox;
use super::piece_base::PieceBase;
use super::simple_pieces::{
    horizontal_direction, make_bounding_box, update_average_ground_height,
    update_height_position_to_lowest_ground_height,
};

fn s(name: &str) -> u16 {
    blocks::default_state(name)
}

fn st(name: &str, props: &[(&str, &str)]) -> u16 {
    let mut state = blocks::default_state(name);
    for &(k, v) in props {
        state = blocks::set_property_opt(state, k, v);
    }
    state
}

fn horizontal_2d_value(d: crate::math::Direction) -> usize {
    match d {
        crate::math::Direction::South => 0,
        crate::math::Direction::West => 1,
        crate::math::Direction::North => 2,
        crate::math::Direction::East => 3,
        _ => 0,
    }
}

// ---------------------------------------------------------------------------
// Desert pyramid
// ---------------------------------------------------------------------------

pub struct DesertPyramidPiece {
    pub(crate) base: PieceBase,
    height_position: i32,
    has_placed_chest: [bool; 4],
    pub(crate) potential_suspicious_sand_world_positions: alloc::vec::Vec<Pos>,
    pub(crate) random_collapsed_roof_pos: Pos,
}

impl DesertPyramidPiece {
    pub(crate) fn reset_post_process_state(&mut self) {
        self.has_placed_chest = [false; 4];
        self.potential_suspicious_sand_world_positions.clear();
    }

    pub(crate) fn new(random: &mut dyn RandomSource, west: i32, north: i32) -> Self {
        let dir = horizontal_direction(random);
        let bbox = make_bounding_box(west, 64, north, dir, 21, 15, 21);
        Self {
            base: PieceBase::new(bbox, Some(dir)),
            height_position: -1,
            has_placed_chest: [false; 4],
            potential_suspicious_sand_world_positions: alloc::vec::Vec::new(),
            random_collapsed_roof_pos: Pos::new(0, 0, 0),
        }
    }

    fn width(&self) -> i32 {
        21
    }
    fn depth(&self) -> i32 {
        21
    }

    pub(crate) fn post_process<const N: usize>(
        &mut self,
        region: &mut FeatureRegion<N>,
        random: &mut dyn RandomSource,
        chunk_bb: &BBox,
    ) {
        let offset = -random.next_int_bound(3);
        if !update_height_position_to_lowest_ground_height(
            &mut self.base,
            &mut self.height_position,
            region,
            offset,
        ) {
            return;
        }
        let width = self.width();
        let depth = self.depth();
        let sandstone = s("sandstone");
        let air = 0u16;
        let cut = s("cut_sandstone");
        let chiseled = s("chiseled_sandstone");
        let orange = s("orange_terracotta");
        let blue = s("blue_terracotta");

        self.base.generate_box(
            region,
            chunk_bb,
            0,
            -4,
            0,
            width - 1,
            0,
            depth - 1,
            sandstone,
            sandstone,
            false,
        );
        for pos in 1..=9 {
            self.base.generate_box(
                region,
                chunk_bb,
                pos,
                pos,
                pos,
                width - 1 - pos,
                pos,
                depth - 1 - pos,
                sandstone,
                sandstone,
                false,
            );
            self.base.generate_box(
                region,
                chunk_bb,
                pos + 1,
                pos,
                pos + 1,
                width - 2 - pos,
                pos,
                depth - 2 - pos,
                air,
                air,
                false,
            );
        }

        for x in 0..width {
            for z in 0..depth {
                self.base
                    .fill_column_down(region, sandstone, x, -5, z, chunk_bb);
            }
        }

        let north_stairs = st("sandstone_stairs", &[("facing", "north")]);
        let south_stairs = st("sandstone_stairs", &[("facing", "south")]);
        let east_stairs = st("sandstone_stairs", &[("facing", "east")]);
        let west_stairs = st("sandstone_stairs", &[("facing", "west")]);
        self.base
            .generate_box(region, chunk_bb, 0, 0, 0, 4, 9, 4, sandstone, air, false);
        self.base.generate_box(
            region, chunk_bb, 1, 10, 1, 3, 10, 3, sandstone, sandstone, false,
        );
        self.base
            .place_block(region, north_stairs, 2, 10, 0, chunk_bb);
        self.base
            .place_block(region, south_stairs, 2, 10, 4, chunk_bb);
        self.base
            .place_block(region, east_stairs, 0, 10, 2, chunk_bb);
        self.base
            .place_block(region, west_stairs, 4, 10, 2, chunk_bb);
        self.base.generate_box(
            region,
            chunk_bb,
            width - 5,
            0,
            0,
            width - 1,
            9,
            4,
            sandstone,
            air,
            false,
        );
        self.base.generate_box(
            region,
            chunk_bb,
            width - 4,
            10,
            1,
            width - 2,
            10,
            3,
            sandstone,
            sandstone,
            false,
        );
        self.base
            .place_block(region, north_stairs, width - 3, 10, 0, chunk_bb);
        self.base
            .place_block(region, south_stairs, width - 3, 10, 4, chunk_bb);
        self.base
            .place_block(region, east_stairs, width - 5, 10, 2, chunk_bb);
        self.base
            .place_block(region, west_stairs, width - 1, 10, 2, chunk_bb);
        self.base
            .generate_box(region, chunk_bb, 8, 0, 0, 12, 4, 4, sandstone, air, false);
        self.base
            .generate_box(region, chunk_bb, 9, 1, 0, 11, 3, 4, air, air, false);
        for (x, y, z) in [
            (9, 1, 1),
            (9, 2, 1),
            (9, 3, 1),
            (10, 3, 1),
            (11, 3, 1),
            (11, 2, 1),
            (11, 1, 1),
        ] {
            self.base.place_block(region, cut, x, y, z, chunk_bb);
        }
        self.base
            .generate_box(region, chunk_bb, 4, 1, 1, 8, 3, 3, sandstone, air, false);
        self.base
            .generate_box(region, chunk_bb, 4, 1, 2, 8, 2, 2, air, air, false);
        self.base
            .generate_box(region, chunk_bb, 12, 1, 1, 16, 3, 3, sandstone, air, false);
        self.base
            .generate_box(region, chunk_bb, 12, 1, 2, 16, 2, 2, air, air, false);
        self.base.generate_box(
            region,
            chunk_bb,
            5,
            4,
            5,
            width - 6,
            4,
            depth - 6,
            sandstone,
            sandstone,
            false,
        );
        self.base
            .generate_box(region, chunk_bb, 9, 4, 9, 11, 4, 11, air, air, false);
        self.base
            .generate_box(region, chunk_bb, 8, 1, 8, 8, 3, 8, cut, cut, false);
        self.base
            .generate_box(region, chunk_bb, 12, 1, 8, 12, 3, 8, cut, cut, false);
        self.base
            .generate_box(region, chunk_bb, 8, 1, 12, 8, 3, 12, cut, cut, false);
        self.base
            .generate_box(region, chunk_bb, 12, 1, 12, 12, 3, 12, cut, cut, false);
        self.base.generate_box(
            region, chunk_bb, 1, 1, 5, 4, 4, 11, sandstone, sandstone, false,
        );
        self.base.generate_box(
            region,
            chunk_bb,
            width - 5,
            1,
            5,
            width - 2,
            4,
            11,
            sandstone,
            sandstone,
            false,
        );
        self.base.generate_box(
            region, chunk_bb, 6, 7, 9, 6, 7, 11, sandstone, sandstone, false,
        );
        self.base.generate_box(
            region,
            chunk_bb,
            width - 7,
            7,
            9,
            width - 7,
            7,
            11,
            sandstone,
            sandstone,
            false,
        );
        self.base
            .generate_box(region, chunk_bb, 5, 5, 9, 5, 7, 11, cut, cut, false);
        self.base.generate_box(
            region,
            chunk_bb,
            width - 6,
            5,
            9,
            width - 6,
            7,
            11,
            cut,
            cut,
            false,
        );
        self.base.place_block(region, air, 5, 5, 10, chunk_bb);
        self.base.place_block(region, air, 5, 6, 10, chunk_bb);
        self.base.place_block(region, air, 6, 6, 10, chunk_bb);
        self.base
            .place_block(region, air, width - 6, 5, 10, chunk_bb);
        self.base
            .place_block(region, air, width - 6, 6, 10, chunk_bb);
        self.base
            .place_block(region, air, width - 7, 6, 10, chunk_bb);
        self.base
            .generate_box(region, chunk_bb, 2, 4, 4, 2, 6, 4, air, air, false);
        self.base.generate_box(
            region,
            chunk_bb,
            width - 3,
            4,
            4,
            width - 3,
            6,
            4,
            air,
            air,
            false,
        );
        self.base
            .place_block(region, north_stairs, 2, 4, 5, chunk_bb);
        self.base
            .place_block(region, north_stairs, 2, 3, 4, chunk_bb);
        self.base
            .place_block(region, north_stairs, width - 3, 4, 5, chunk_bb);
        self.base
            .place_block(region, north_stairs, width - 3, 3, 4, chunk_bb);
        self.base.generate_box(
            region, chunk_bb, 1, 1, 3, 2, 2, 3, sandstone, sandstone, false,
        );
        self.base.generate_box(
            region,
            chunk_bb,
            width - 3,
            1,
            3,
            width - 2,
            2,
            3,
            sandstone,
            sandstone,
            false,
        );
        self.base.place_block(region, sandstone, 1, 1, 2, chunk_bb);
        self.base
            .place_block(region, sandstone, width - 2, 1, 2, chunk_bb);
        self.base
            .place_block(region, s("sandstone_slab"), 1, 2, 2, chunk_bb);
        self.base
            .place_block(region, s("sandstone_slab"), width - 2, 2, 2, chunk_bb);
        self.base
            .place_block(region, west_stairs, 2, 1, 2, chunk_bb);
        self.base
            .place_block(region, east_stairs, width - 3, 1, 2, chunk_bb);
        self.base.generate_box(
            region, chunk_bb, 4, 3, 5, 4, 3, 17, sandstone, sandstone, false,
        );
        self.base.generate_box(
            region,
            chunk_bb,
            width - 5,
            3,
            5,
            width - 5,
            3,
            17,
            sandstone,
            sandstone,
            false,
        );
        self.base
            .generate_box(region, chunk_bb, 3, 1, 5, 4, 2, 16, air, air, false);
        self.base.generate_box(
            region,
            chunk_bb,
            width - 6,
            1,
            5,
            width - 5,
            2,
            16,
            air,
            air,
            false,
        );

        let mut z = 5;
        while z <= 17 {
            self.base.place_block(region, cut, 4, 1, z, chunk_bb);
            self.base.place_block(region, chiseled, 4, 2, z, chunk_bb);
            self.base
                .place_block(region, cut, width - 5, 1, z, chunk_bb);
            self.base
                .place_block(region, chiseled, width - 5, 2, z, chunk_bb);
            z += 2;
        }

        for (x, y, z) in [
            (10, 0, 7),
            (10, 0, 8),
            (9, 0, 9),
            (11, 0, 9),
            (8, 0, 10),
            (12, 0, 10),
            (7, 0, 10),
            (13, 0, 10),
            (9, 0, 11),
            (11, 0, 11),
            (10, 0, 12),
            (10, 0, 13),
        ] {
            self.base.place_block(region, orange, x, y, z, chunk_bb);
        }
        self.base.place_block(region, blue, 10, 0, 10, chunk_bb);

        let mut x = 0;
        while x < width {
            for (y, z, state) in [
                (2, 1, cut),
                (2, 2, orange),
                (2, 3, cut),
                (3, 1, cut),
                (3, 2, orange),
                (3, 3, cut),
                (4, 1, orange),
                (4, 2, chiseled),
                (4, 3, orange),
                (5, 1, cut),
                (5, 2, orange),
                (5, 3, cut),
                (6, 1, orange),
                (6, 2, chiseled),
                (6, 3, orange),
                (7, 1, orange),
                (7, 2, orange),
                (7, 3, orange),
                (8, 1, cut),
                (8, 2, cut),
                (8, 3, cut),
            ] {
                self.base.place_block(region, state, x, y, z, chunk_bb);
            }
            x += width - 1;
        }

        let mut x = 2;
        while x <= width - 3 {
            for (dx, state) in [(-1, cut), (0, orange), (1, cut)] {
                self.base.place_block(region, state, x + dx, 2, 0, chunk_bb);
                self.base.place_block(region, state, x + dx, 3, 0, chunk_bb);
            }
            for (dx, state) in [(-1, orange), (0, chiseled), (1, orange)] {
                self.base.place_block(region, state, x + dx, 4, 0, chunk_bb);
            }
            for (dx, state) in [(-1, cut), (0, orange), (1, cut)] {
                self.base.place_block(region, state, x + dx, 5, 0, chunk_bb);
            }
            for (dx, state) in [(-1, orange), (0, chiseled), (1, orange)] {
                self.base.place_block(region, state, x + dx, 6, 0, chunk_bb);
            }
            for (dx, state) in [(-1, orange), (0, orange), (1, orange)] {
                self.base.place_block(region, state, x + dx, 7, 0, chunk_bb);
            }
            for (dx, state) in [(-1, cut), (0, cut), (1, cut)] {
                self.base.place_block(region, state, x + dx, 8, 0, chunk_bb);
            }
            x += width - 3 - 2;
        }

        self.base
            .generate_box(region, chunk_bb, 8, 4, 0, 12, 6, 0, cut, cut, false);
        self.base.place_block(region, air, 8, 6, 0, chunk_bb);
        self.base.place_block(region, air, 12, 6, 0, chunk_bb);
        self.base.place_block(region, orange, 9, 5, 0, chunk_bb);
        self.base.place_block(region, chiseled, 10, 5, 0, chunk_bb);
        self.base.place_block(region, orange, 11, 5, 0, chunk_bb);
        self.base
            .generate_box(region, chunk_bb, 8, -14, 8, 12, -11, 12, cut, cut, false);
        self.base.generate_box(
            region, chunk_bb, 8, -10, 8, 12, -10, 12, chiseled, chiseled, false,
        );
        self.base
            .generate_box(region, chunk_bb, 8, -9, 8, 12, -9, 12, cut, cut, false);
        self.base.generate_box(
            region, chunk_bb, 8, -8, 8, 12, -1, 12, sandstone, sandstone, false,
        );
        self.base
            .generate_box(region, chunk_bb, 9, -11, 9, 11, -1, 11, air, air, false);
        self.base
            .place_block(region, s("stone_pressure_plate"), 10, -11, 10, chunk_bb);
        self.base.generate_box(
            region,
            chunk_bb,
            9,
            -13,
            9,
            11,
            -13,
            11,
            s("tnt"),
            air,
            false,
        );
        self.base.place_block(region, air, 8, -11, 10, chunk_bb);
        self.base.place_block(region, air, 8, -10, 10, chunk_bb);
        self.base
            .place_block(region, chiseled, 7, -10, 10, chunk_bb);
        self.base.place_block(region, cut, 7, -11, 10, chunk_bb);
        self.base.place_block(region, air, 12, -11, 10, chunk_bb);
        self.base.place_block(region, air, 12, -10, 10, chunk_bb);
        self.base
            .place_block(region, chiseled, 13, -10, 10, chunk_bb);
        self.base.place_block(region, cut, 13, -11, 10, chunk_bb);
        self.base.place_block(region, air, 10, -11, 8, chunk_bb);
        self.base.place_block(region, air, 10, -10, 8, chunk_bb);
        self.base
            .place_block(region, chiseled, 10, -10, 7, chunk_bb);
        self.base.place_block(region, cut, 10, -11, 7, chunk_bb);
        self.base.place_block(region, air, 10, -11, 12, chunk_bb);
        self.base.place_block(region, air, 10, -10, 12, chunk_bb);
        self.base
            .place_block(region, chiseled, 10, -10, 13, chunk_bb);
        self.base.place_block(region, cut, 10, -11, 13, chunk_bb);

        for direction in crate::math::Direction::HORIZONTAL {
            let idx = horizontal_2d_value(direction);
            if !self.has_placed_chest[idx] {
                let xo = direction.step_x() * 2;
                let zo = direction.step_z() * 2;
                self.has_placed_chest[idx] = self.base.create_chest_local(
                    region,
                    chunk_bb,
                    random,
                    10 + xo,
                    -11,
                    10 + zo,
                    None,
                );
            }
        }

        self.add_cellar(region, chunk_bb);
    }

    fn add_cellar<const N: usize>(&mut self, region: &mut FeatureRegion<N>, chunk_bb: &BBox) {
        let room_center = Pos::new(16, -4, 13);
        self.add_cellar_stairs(room_center, region, chunk_bb);
        self.add_cellar_room(room_center, region, chunk_bb);
    }

    fn add_cellar_stairs<const N: usize>(
        &mut self,
        room_center: Pos,
        region: &mut FeatureRegion<N>,
        chunk_bb: &BBox,
    ) {
        let x = room_center.x;
        let y = room_center.y;
        let z = room_center.z;
        let sandstone_stairs = s("sandstone_stairs");
        let rotated = blocks::rotate_state(
            sandstone_stairs,
            crate::blocks::Rotation::CounterClockwise90,
        );
        self.base.place_block(region, rotated, 13, -1, 17, chunk_bb);
        self.base.place_block(region, rotated, 14, -2, 17, chunk_bb);
        self.base.place_block(region, rotated, 15, -3, 17, chunk_bb);
        let sand = s("sand");
        let sandstone = s("sandstone");
        let variant = region.level_random.next_bool();
        for (dx, dy, state) in [
            (-4, 4, sand),
            (-3, 4, sand),
            (-2, 4, sand),
            (-1, 4, sand),
            (0, 4, sand),
            (-2, 3, sand),
            (-1, 3, if variant { sand } else { sandstone }),
            (0, 3, if !variant { sand } else { sandstone }),
            (-1, 2, sand),
            (0, 2, sandstone),
            (0, 1, sand),
        ] {
            self.base
                .place_block(region, state, x + dx, y + dy, z + 4, chunk_bb);
        }
    }

    fn add_cellar_room<const N: usize>(
        &mut self,
        room_center: Pos,
        region: &mut FeatureRegion<N>,
        chunk_bb: &BBox,
    ) {
        let x = room_center.x;
        let y = room_center.y;
        let z = room_center.z;
        let cut = s("cut_sandstone");
        let hiero = s("chiseled_sandstone");
        self.base.generate_box(
            region,
            chunk_bb,
            x - 3,
            y + 1,
            z - 3,
            x - 3,
            y + 1,
            z + 2,
            cut,
            cut,
            true,
        );
        self.base.generate_box(
            region,
            chunk_bb,
            x + 3,
            y + 1,
            z - 3,
            x + 3,
            y + 1,
            z + 2,
            cut,
            cut,
            true,
        );
        self.base.generate_box(
            region,
            chunk_bb,
            x - 3,
            y + 1,
            z - 3,
            x + 3,
            y + 1,
            z - 2,
            cut,
            cut,
            true,
        );
        self.base.generate_box(
            region,
            chunk_bb,
            x - 3,
            y + 1,
            z + 3,
            x + 3,
            y + 1,
            z + 3,
            cut,
            cut,
            true,
        );
        self.base.generate_box(
            region,
            chunk_bb,
            x - 3,
            y + 2,
            z - 3,
            x - 3,
            y + 2,
            z + 2,
            hiero,
            hiero,
            true,
        );
        self.base.generate_box(
            region,
            chunk_bb,
            x + 3,
            y + 2,
            z - 3,
            x + 3,
            y + 2,
            z + 2,
            hiero,
            hiero,
            true,
        );
        self.base.generate_box(
            region,
            chunk_bb,
            x - 3,
            y + 2,
            z - 3,
            x + 3,
            y + 2,
            z - 2,
            hiero,
            hiero,
            true,
        );
        self.base.generate_box(
            region,
            chunk_bb,
            x - 3,
            y + 2,
            z + 3,
            x + 3,
            y + 2,
            z + 3,
            hiero,
            hiero,
            true,
        );
        self.base.generate_box(
            region,
            chunk_bb,
            x - 3,
            -1,
            z - 3,
            x - 3,
            -1,
            z + 2,
            cut,
            cut,
            true,
        );
        self.base.generate_box(
            region,
            chunk_bb,
            x + 3,
            -1,
            z - 3,
            x + 3,
            -1,
            z + 2,
            cut,
            cut,
            true,
        );
        self.base.generate_box(
            region,
            chunk_bb,
            x - 3,
            -1,
            z - 3,
            x + 3,
            -1,
            z - 2,
            cut,
            cut,
            true,
        );
        self.base.generate_box(
            region,
            chunk_bb,
            x - 3,
            -1,
            z + 3,
            x + 3,
            -1,
            z + 3,
            cut,
            cut,
            true,
        );
        self.place_sand_box(x - 2, y + 1, z - 2, x + 2, y + 3, z + 2);
        self.place_collapsed_roof(region, chunk_bb, x - 2, y + 4, z - 2, x + 2, z + 2);
        let orange = s("orange_terracotta");
        let blue = s("blue_terracotta");
        self.base.place_block(region, blue, x, y, z, chunk_bb);
        for (dx, dz) in [
            (1, -1),
            (1, 1),
            (-1, -1),
            (-1, 1),
            (2, 0),
            (-2, 0),
            (0, 2),
            (0, -2),
            (3, 0),
        ] {
            self.base
                .place_block(region, orange, x + dx, y, z + dz, chunk_bb);
        }
        self.place_sand(x + 3, y + 1, z);
        self.place_sand(x + 3, y + 2, z);
        self.base
            .place_block(region, cut, x + 4, y + 1, z, chunk_bb);
        self.base
            .place_block(region, hiero, x + 4, y + 2, z, chunk_bb);
        self.base.place_block(region, orange, x - 3, y, z, chunk_bb);
        self.place_sand(x - 3, y + 1, z);
        self.place_sand(x - 3, y + 2, z);
        self.base
            .place_block(region, cut, x - 4, y + 1, z, chunk_bb);
        self.base
            .place_block(region, hiero, x - 4, y + 2, z, chunk_bb);
        self.base.place_block(region, orange, x, y, z + 3, chunk_bb);
        self.place_sand(x, y + 1, z + 3);
        self.place_sand(x, y + 2, z + 3);
        self.base.place_block(region, orange, x, y, z - 3, chunk_bb);
        self.place_sand(x, y + 1, z - 3);
        self.place_sand(x, y + 2, z - 3);
        self.base
            .place_block(region, cut, x, y + 1, z - 4, chunk_bb);
        self.base.place_block(region, hiero, x, -2, z - 4, chunk_bb);
    }

    fn place_sand(&mut self, x: i32, y: i32, z: i32) {
        let pos = self.base.world_pos(x, y, z);
        self.potential_suspicious_sand_world_positions.push(pos);
    }

    #[allow(clippy::too_many_arguments)]
    fn place_sand_box(&mut self, x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                for z in z0..=z1 {
                    self.place_sand(x, y, z);
                }
            }
        }
    }

    fn place_collapsed_roof_piece<const N: usize>(
        &self,
        region: &mut FeatureRegion<N>,
        x: i32,
        y: i32,
        z: i32,
        chunk_bb: &BBox,
    ) {
        let state = if region.level_random.next_float() < 0.33f32 {
            s("sandstone")
        } else {
            s("sand")
        };
        self.base.place_block(region, state, x, y, z, chunk_bb);
    }

    #[allow(clippy::too_many_arguments)]
    fn place_collapsed_roof<const N: usize>(
        &mut self,
        region: &mut FeatureRegion<N>,
        chunk_bb: &BBox,
        x0: i32,
        y0: i32,
        z0: i32,
        x1: i32,
        z1: i32,
    ) {
        for x in x0..=x1 {
            for z in z0..=z1 {
                self.place_collapsed_roof_piece(region, x, y0, z, chunk_bb);
            }
        }
        let world = self.base.world_pos(x0, y0, z0);
        let mut base_random = LegacyRandom::new(region.seed);
        let factory = base_random.fork_positional();
        let mut positional = factory.at(world.x, world.y, world.z);
        let roof_x = x0 + positional.next_int_bound(x1 - x0 + 1);
        let roof_z = z0 + positional.next_int_bound(z1 - z0 + 1);
        let wx = self.world_x(roof_x, roof_z);
        let wy = self.world_y(y0);
        let wz = self.world_z(roof_x, roof_z);
        self.random_collapsed_roof_pos = Pos::new(wx, wy, wz);
    }

    fn world_x(&self, x: i32, z: i32) -> i32 {
        match self.base.orientation {
            None => x,
            Some(crate::math::Direction::North) | Some(crate::math::Direction::South) => {
                self.base.bbox.min_x + x
            }
            Some(crate::math::Direction::West) => self.base.bbox.max_x - z,
            Some(crate::math::Direction::East) => self.base.bbox.min_x + z,
            _ => x,
        }
    }
    fn world_y(&self, y: i32) -> i32 {
        if self.base.orientation.is_none() {
            y
        } else {
            y + self.base.bbox.min_y
        }
    }
    fn world_z(&self, x: i32, z: i32) -> i32 {
        match self.base.orientation {
            None => z,
            Some(crate::math::Direction::North) => self.base.bbox.max_z - z,
            Some(crate::math::Direction::South) => self.base.bbox.min_z + z,
            Some(crate::math::Direction::West) | Some(crate::math::Direction::East) => {
                self.base.bbox.min_z + x
            }
            _ => z,
        }
    }
}

// ---------------------------------------------------------------------------
// Jungle temple
// ---------------------------------------------------------------------------

pub struct JungleTemplePiece {
    pub(crate) base: PieceBase,
    height_position: i32,
    placed_main_chest: bool,
    placed_hidden_chest: bool,
    placed_trap1: bool,
    placed_trap2: bool,
}

impl JungleTemplePiece {
    pub(crate) fn reset_post_process_state(&mut self) {
        self.placed_main_chest = false;
        self.placed_hidden_chest = false;
        self.placed_trap1 = false;
        self.placed_trap2 = false;
    }

    pub(crate) fn new(random: &mut dyn RandomSource, west: i32, north: i32) -> Self {
        let dir = horizontal_direction(random);
        let bbox = make_bounding_box(west, 64, north, dir, 12, 10, 15);
        Self {
            base: PieceBase::new(bbox, Some(dir)),
            height_position: -1,
            placed_main_chest: false,
            placed_hidden_chest: false,
            placed_trap1: false,
            placed_trap2: false,
        }
    }

    fn stone_selector(random: &mut dyn RandomSource) -> u16 {
        if random.next_float() < 0.4f32 {
            s("cobblestone")
        } else {
            s("mossy_cobblestone")
        }
    }

    pub(crate) fn post_process<const N: usize>(
        &mut self,
        region: &mut FeatureRegion<N>,
        random: &mut dyn RandomSource,
        chunk_bb: &BBox,
    ) {
        if !update_average_ground_height(
            &mut self.base,
            &mut self.height_position,
            region,
            chunk_bb,
            0,
        ) {
            return;
        }
        let width = 12;
        let depth = 15;
        let cobble = s("cobblestone");
        let mossy = s("mossy_cobblestone");
        let _ = (cobble, mossy);
        let mut sel = |random: &mut dyn RandomSource, _x: i32, _y: i32, _z: i32, _edge: bool| {
            Self::stone_selector(random)
        };
        // Boxes with STONE_SELECTOR.
        let boxes: &[(i32, i32, i32, i32, i32, i32)] = &[
            (0, -4, 0, width - 1, 0, depth - 1),
            (2, 1, 2, 9, 2, 2),
            (2, 1, 12, 9, 2, 12),
            (2, 1, 3, 2, 2, 11),
            (9, 1, 3, 9, 2, 11),
            (1, 3, 1, 10, 6, 1),
            (1, 3, 13, 10, 6, 13),
            (1, 3, 2, 1, 6, 12),
            (10, 3, 2, 10, 6, 12),
            (2, 3, 2, 9, 3, 12),
            (2, 6, 2, 9, 6, 12),
            (3, 7, 3, 8, 7, 11),
            (4, 8, 4, 7, 8, 10),
        ];
        for &(x0, y0, z0, x1, y1, z1) in boxes {
            self.base.generate_box_selector(
                region, chunk_bb, x0, y0, z0, x1, y1, z1, false, random, &mut sel,
            );
        }

        // Air boxes.
        for &(x0, y0, z0, x1, y1, z1) in &[
            (3, 1, 3, 8, 2, 11),
            (4, 3, 6, 7, 3, 9),
            (2, 4, 2, 9, 5, 12),
            (4, 6, 5, 7, 6, 9),
            (5, 7, 6, 6, 7, 8),
            (5, 1, 2, 6, 2, 2),
            (5, 2, 12, 6, 2, 12),
            (5, 5, 1, 6, 5, 1),
            (5, 5, 13, 6, 5, 13),
        ] {
            self.base
                .generate_air_box(region, chunk_bb, x0, y0, z0, x1, y1, z1);
        }
        self.base.place_block(region, 0, 1, 5, 5, chunk_bb);
        self.base.place_block(region, 0, 10, 5, 5, chunk_bb);
        self.base.place_block(region, 0, 1, 5, 9, chunk_bb);
        self.base.place_block(region, 0, 10, 5, 9, chunk_bb);

        let mut z = 0;
        while z <= 14 {
            for x in [2, 4, 7, 9] {
                self.base.generate_box_selector(
                    region, chunk_bb, x, 4, z, x, 5, z, false, random, &mut sel,
                );
            }
            z += 14;
        }
        self.base
            .generate_box_selector(region, chunk_bb, 5, 6, 0, 6, 6, 0, false, random, &mut sel);

        let mut x = 0;
        while x <= 11 {
            let mut z = 2;
            while z <= 12 {
                self.base.generate_box_selector(
                    region, chunk_bb, x, 4, z, x, 5, z, false, random, &mut sel,
                );
                z += 2;
            }
            self.base
                .generate_box_selector(region, chunk_bb, x, 6, 5, x, 6, 5, false, random, &mut sel);
            self.base
                .generate_box_selector(region, chunk_bb, x, 6, 9, x, 6, 9, false, random, &mut sel);
            x += 11;
        }
        for &(a, b, c, d, e, f) in &[
            (2, 7, 2, 2, 9, 2),
            (9, 7, 2, 9, 9, 2),
            (2, 7, 12, 2, 9, 12),
            (9, 7, 12, 9, 9, 12),
            (4, 9, 4, 4, 9, 4),
            (7, 9, 4, 7, 9, 4),
            (4, 9, 10, 4, 9, 10),
            (7, 9, 10, 7, 9, 10),
            (5, 9, 7, 6, 9, 7),
        ] {
            self.base
                .generate_box_selector(region, chunk_bb, a, b, c, d, e, f, false, random, &mut sel);
        }

        let east_stairs = st("cobblestone_stairs", &[("facing", "east")]);
        let west_stairs = st("cobblestone_stairs", &[("facing", "west")]);
        let south_stairs = st("cobblestone_stairs", &[("facing", "south")]);
        let north_stairs = st("cobblestone_stairs", &[("facing", "north")]);
        self.base
            .place_block(region, north_stairs, 5, 9, 6, chunk_bb);
        self.base
            .place_block(region, north_stairs, 6, 9, 6, chunk_bb);
        self.base
            .place_block(region, south_stairs, 5, 9, 8, chunk_bb);
        self.base
            .place_block(region, south_stairs, 6, 9, 8, chunk_bb);
        for x in 4..=7 {
            self.base
                .place_block(region, north_stairs, x, 0, 0, chunk_bb);
        }
        self.base
            .place_block(region, north_stairs, 4, 1, 8, chunk_bb);
        self.base
            .place_block(region, north_stairs, 4, 2, 9, chunk_bb);
        self.base
            .place_block(region, north_stairs, 4, 3, 10, chunk_bb);
        self.base
            .place_block(region, north_stairs, 7, 1, 8, chunk_bb);
        self.base
            .place_block(region, north_stairs, 7, 2, 9, chunk_bb);
        self.base
            .place_block(region, north_stairs, 7, 3, 10, chunk_bb);
        self.base
            .generate_box_selector(region, chunk_bb, 4, 1, 9, 4, 1, 9, false, random, &mut sel);
        self.base
            .generate_box_selector(region, chunk_bb, 7, 1, 9, 7, 1, 9, false, random, &mut sel);
        self.base.generate_box_selector(
            region, chunk_bb, 4, 1, 10, 7, 2, 10, false, random, &mut sel,
        );
        self.base
            .generate_box_selector(region, chunk_bb, 5, 4, 5, 6, 4, 5, false, random, &mut sel);
        self.base
            .place_block(region, east_stairs, 4, 4, 5, chunk_bb);
        self.base
            .place_block(region, west_stairs, 7, 4, 5, chunk_bb);

        for i in 0..4 {
            self.base
                .place_block(region, south_stairs, 5, 0 - i, 6 + i, chunk_bb);
            self.base
                .place_block(region, south_stairs, 6, 0 - i, 6 + i, chunk_bb);
            self.base
                .generate_air_box(region, chunk_bb, 5, 0 - i, 7 + i, 6, 0 - i, 9 + i);
        }

        self.base
            .generate_air_box(region, chunk_bb, 1, -3, 12, 10, -1, 13);
        self.base
            .generate_air_box(region, chunk_bb, 1, -3, 1, 3, -1, 13);
        self.base
            .generate_air_box(region, chunk_bb, 1, -3, 1, 9, -1, 5);

        let mut z = 1;
        while z <= 13 {
            self.base.generate_box_selector(
                region, chunk_bb, 1, -3, z, 1, -2, z, false, random, &mut sel,
            );
            z += 2;
        }
        let mut z = 2;
        while z <= 12 {
            self.base.generate_box_selector(
                region, chunk_bb, 1, -1, z, 3, -1, z, false, random, &mut sel,
            );
            z += 2;
        }
        for &(a, b, c, d, e, f) in &[
            (2, -2, 1, 5, -2, 1),
            (7, -2, 1, 9, -2, 1),
            (6, -3, 1, 6, -3, 1),
            (6, -1, 1, 6, -1, 1),
        ] {
            self.base
                .generate_box_selector(region, chunk_bb, a, b, c, d, e, f, false, random, &mut sel);
        }

        let hook_east = st("tripwire_hook", &[("facing", "east"), ("attached", "true")]);
        let hook_west = st("tripwire_hook", &[("facing", "west"), ("attached", "true")]);
        let hook_north = st(
            "tripwire_hook",
            &[("facing", "north"), ("attached", "true")],
        );
        let hook_south = st(
            "tripwire_hook",
            &[("facing", "south"), ("attached", "true")],
        );
        self.base.place_block(region, hook_east, 1, -3, 8, chunk_bb);
        self.base.place_block(region, hook_west, 4, -3, 8, chunk_bb);
        let tripwire_ew = st(
            "tripwire",
            &[("east", "true"), ("west", "true"), ("attached", "true")],
        );
        self.base
            .place_block(region, tripwire_ew, 2, -3, 8, chunk_bb);
        self.base
            .place_block(region, tripwire_ew, 3, -3, 8, chunk_bb);
        let redstone_ns = st("redstone_wire", &[("north", "side"), ("south", "side")]);
        for z in 2..=7 {
            self.base
                .place_block(region, redstone_ns, 5, -3, z, chunk_bb);
        }
        let redstone_nw = st("redstone_wire", &[("north", "side"), ("west", "side")]);
        let redstone_ew = st("redstone_wire", &[("east", "side"), ("west", "side")]);
        self.base
            .place_block(region, redstone_nw, 5, -3, 1, chunk_bb);
        self.base
            .place_block(region, redstone_ew, 4, -3, 1, chunk_bb);
        self.base.place_block(region, mossy, 3, -3, 1, chunk_bb);
        if !self.placed_trap1 {
            self.placed_trap1 = self.create_dispenser(region, chunk_bb, random, 3, -2, 1, "north");
        }
        self.base
            .place_block(region, st("vine", &[("south", "true")]), 3, -2, 2, chunk_bb);
        self.base
            .place_block(region, hook_north, 7, -3, 1, chunk_bb);
        self.base
            .place_block(region, hook_south, 7, -3, 5, chunk_bb);
        let tripwire_ns = st(
            "tripwire",
            &[("north", "true"), ("south", "true"), ("attached", "true")],
        );
        for z in 2..=4 {
            self.base
                .place_block(region, tripwire_ns, 7, -3, z, chunk_bb);
        }
        self.base
            .place_block(region, redstone_ew, 8, -3, 6, chunk_bb);
        self.base.place_block(
            region,
            st("redstone_wire", &[("west", "side"), ("south", "side")]),
            9,
            -3,
            6,
            chunk_bb,
        );
        self.base.place_block(
            region,
            st("redstone_wire", &[("north", "side"), ("south", "up")]),
            9,
            -3,
            5,
            chunk_bb,
        );
        self.base.place_block(region, mossy, 9, -3, 4, chunk_bb);
        self.base
            .place_block(region, redstone_ns, 9, -2, 4, chunk_bb);
        if !self.placed_trap2 {
            self.placed_trap2 = self.create_dispenser(region, chunk_bb, random, 9, -2, 3, "west");
        }
        self.base
            .place_block(region, st("vine", &[("east", "true")]), 8, -1, 3, chunk_bb);
        self.base
            .place_block(region, st("vine", &[("east", "true")]), 8, -2, 3, chunk_bb);
        if !self.placed_main_chest {
            self.placed_main_chest = self
                .base
                .create_chest_local(region, chunk_bb, random, 8, -3, 3, None);
        }
        for (x, y, z) in [
            (9, -3, 2),
            (8, -3, 1),
            (4, -3, 5),
            (5, -2, 5),
            (5, -1, 5),
            (6, -3, 5),
            (7, -2, 5),
            (7, -1, 5),
            (8, -3, 5),
        ] {
            self.base.place_block(region, mossy, x, y, z, chunk_bb);
        }
        self.base.generate_box_selector(
            region, chunk_bb, 9, -1, 1, 9, -1, 5, false, random, &mut sel,
        );
        self.base
            .generate_air_box(region, chunk_bb, 8, -3, 8, 10, -1, 10);
        let chiseled = s("chiseled_stone_bricks");
        self.base.place_block(region, chiseled, 8, -2, 11, chunk_bb);
        self.base.place_block(region, chiseled, 9, -2, 11, chunk_bb);
        self.base
            .place_block(region, chiseled, 10, -2, 11, chunk_bb);
        let lever = st("lever", &[("facing", "north"), ("face", "wall")]);
        self.base.place_block(region, lever, 8, -2, 12, chunk_bb);
        self.base.place_block(region, lever, 9, -2, 12, chunk_bb);
        self.base.place_block(region, lever, 10, -2, 12, chunk_bb);
        self.base.generate_box_selector(
            region, chunk_bb, 8, -3, 8, 8, -3, 10, false, random, &mut sel,
        );
        self.base.generate_box_selector(
            region, chunk_bb, 10, -3, 8, 10, -3, 10, false, random, &mut sel,
        );
        self.base.place_block(region, mossy, 10, -2, 9, chunk_bb);
        self.base
            .place_block(region, redstone_ns, 8, -2, 9, chunk_bb);
        self.base
            .place_block(region, redstone_ns, 8, -2, 10, chunk_bb);
        self.base.place_block(
            region,
            st(
                "redstone_wire",
                &[
                    ("north", "side"),
                    ("south", "side"),
                    ("east", "side"),
                    ("west", "side"),
                ],
            ),
            10,
            -1,
            9,
            chunk_bb,
        );
        self.base.place_block(
            region,
            st("sticky_piston", &[("facing", "up")]),
            9,
            -2,
            8,
            chunk_bb,
        );
        self.base.place_block(
            region,
            st("sticky_piston", &[("facing", "west")]),
            10,
            -2,
            8,
            chunk_bb,
        );
        self.base.place_block(
            region,
            st("sticky_piston", &[("facing", "west")]),
            10,
            -1,
            8,
            chunk_bb,
        );
        self.base.place_block(
            region,
            st("repeater", &[("facing", "north")]),
            10,
            -2,
            10,
            chunk_bb,
        );
        if !self.placed_hidden_chest {
            self.placed_hidden_chest = self
                .base
                .create_chest_local(region, chunk_bb, random, 9, -3, 10, None);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn create_dispenser<const N: usize>(
        &self,
        region: &mut FeatureRegion<N>,
        chunk_bb: &BBox,
        random: &mut dyn RandomSource,
        x: i32,
        y: i32,
        z: i32,
        facing: &str,
    ) -> bool {
        let pos = self.base.world_pos(x, y, z);
        if chunk_bb.is_inside_pos(pos)
            && blocks::block_name(region.get_block(pos.x, pos.y, pos.z)) != "dispenser"
        {
            let state = st("dispenser", &[("facing", facing)]);
            self.base.place_block(region, state, x, y, z, chunk_bb);
            random.next_long();
            true
        } else {
            false
        }
    }
}
