//! Common `StructurePiece` geometry helpers.

use crate::blocks::{self, Mirror, Rotation};
use crate::feature::region::{FeatureRegion, HeightmapType, Pos};
use crate::math::{Direction, RandomSource};

use super::bbox::BBox;

#[derive(Clone, Copy, Debug)]
pub struct PieceBase {
    pub(crate) bbox: BBox,
    pub(crate) orientation: Option<Direction>,
    pub(crate) mirror: Mirror,
    pub(crate) rotation: Rotation,
}

type BoxSelector<'a> = &'a mut dyn FnMut(&mut dyn RandomSource, i32, i32, i32, bool) -> u16;

#[allow(dead_code)]
impl PieceBase {
    pub(crate) fn new(bbox: BBox, orientation: Option<Direction>) -> Self {
        let mut b = Self {
            bbox,
            orientation: None,
            mirror: Mirror::None,
            rotation: Rotation::None,
        };
        b.set_orientation(orientation);
        b
    }

    fn set_orientation(&mut self, orientation: Option<Direction>) {
        self.orientation = orientation;
        match orientation {
            Some(Direction::South) => {
                self.mirror = Mirror::LeftRight;
                self.rotation = Rotation::None;
            }
            Some(Direction::West) => {
                self.mirror = Mirror::LeftRight;
                self.rotation = Rotation::Clockwise90;
            }
            Some(Direction::East) => {
                self.mirror = Mirror::None;
                self.rotation = Rotation::Clockwise90;
            }
            _ => {
                self.mirror = Mirror::None;
                self.rotation = Rotation::None;
            }
        }
    }

    pub(crate) fn move_by(&mut self, dx: i32, dy: i32, dz: i32) {
        self.bbox = self.bbox.moved(dx, dy, dz);
    }

    pub(crate) fn world_pos(&self, x: i32, y: i32, z: i32) -> Pos {
        let wx = match self.orientation {
            None => x,
            Some(Direction::North) | Some(Direction::South) => self.bbox.min_x + x,
            Some(Direction::West) => self.bbox.max_x - z,
            Some(Direction::East) => self.bbox.min_x + z,
            _ => x,
        };
        let wy = if self.orientation.is_none() {
            y
        } else {
            y + self.bbox.min_y
        };
        let wz = match self.orientation {
            None => z,
            Some(Direction::North) => self.bbox.max_z - z,
            Some(Direction::South) => self.bbox.min_z + z,
            Some(Direction::West) | Some(Direction::East) => self.bbox.min_z + x,
            _ => z,
        };
        Pos::new(wx, wy, wz)
    }

    fn transformed_state(&self, state: u16) -> u16 {
        blocks::transform_state(state, self.mirror, self.rotation)
    }

    pub(crate) fn place_block<const N: usize>(
        &self,
        region: &mut FeatureRegion<N>,
        state: u16,
        x: i32,
        y: i32,
        z: i32,
        chunk_bb: &BBox,
    ) {
        let pos = self.world_pos(x, y, z);
        if chunk_bb.is_inside_pos(pos) {
            let st = self.transformed_state(state);
            region.set_block_with_flags(pos.x, pos.y, pos.z, st, 2);
            if is_shape_check_block(st) {
                region.mark_pos(pos);
            }
        }
    }

    pub(crate) fn get_block<const N: usize>(
        &self,
        region: &FeatureRegion<N>,
        x: i32,
        y: i32,
        z: i32,
        chunk_bb: &BBox,
    ) -> u16 {
        let pos = self.world_pos(x, y, z);
        if !chunk_bb.is_inside_pos(pos) {
            0
        } else {
            region.get_block(pos.x, pos.y, pos.z)
        }
    }

    pub(crate) fn is_interior<const N: usize>(
        &self,
        region: &FeatureRegion<N>,
        x: i32,
        y: i32,
        z: i32,
        chunk_bb: &BBox,
    ) -> bool {
        let pos = self.world_pos(x, y + 1, z);
        if !chunk_bb.is_inside_pos(pos) {
            false
        } else {
            pos.y < region.get_height(HeightmapType::OceanFloorWg, pos.x, pos.z)
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn generate_air_box<const N: usize>(
        &self,
        region: &mut FeatureRegion<N>,
        chunk_bb: &BBox,
        x0: i32,
        y0: i32,
        z0: i32,
        x1: i32,
        y1: i32,
        z1: i32,
    ) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                for z in z0..=z1 {
                    self.place_block(region, 0, x, y, z, chunk_bb);
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn generate_box<const N: usize>(
        &self,
        region: &mut FeatureRegion<N>,
        chunk_bb: &BBox,
        x0: i32,
        y0: i32,
        z0: i32,
        x1: i32,
        y1: i32,
        z1: i32,
        edge: u16,
        fill: u16,
        skip_air: bool,
    ) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                for z in z0..=z1 {
                    if !skip_air || !blocks::is_air(self.get_block(region, x, y, z, chunk_bb)) {
                        if y != y0 && y != y1 && x != x0 && x != x1 && z != z0 && z != z1 {
                            self.place_block(region, fill, x, y, z, chunk_bb);
                        } else {
                            self.place_block(region, edge, x, y, z, chunk_bb);
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn generate_box_bb<const N: usize>(
        &self,
        region: &mut FeatureRegion<N>,
        chunk_bb: &BBox,
        bb: &BBox,
        edge: u16,
        fill: u16,
        skip_air: bool,
    ) {
        self.generate_box(
            region, chunk_bb, bb.min_x, bb.min_y, bb.min_z, bb.max_x, bb.max_y, bb.max_z, edge,
            fill, skip_air,
        );
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn generate_box_selector<const N: usize>(
        &self,
        region: &mut FeatureRegion<N>,
        chunk_bb: &BBox,
        x0: i32,
        y0: i32,
        z0: i32,
        x1: i32,
        y1: i32,
        z1: i32,
        skip_air: bool,
        random: &mut dyn RandomSource,
        selector: BoxSelector<'_>,
    ) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                for z in z0..=z1 {
                    if !skip_air || !blocks::is_air(self.get_block(region, x, y, z, chunk_bb)) {
                        let edge = y == y0 || y == y1 || x == x0 || x == x1 || z == z0 || z == z1;
                        let st = selector(random, x, y, z, edge);
                        self.place_block(region, st, x, y, z, chunk_bb);
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn generate_maybe_box<const N: usize>(
        &self,
        region: &mut FeatureRegion<N>,
        chunk_bb: &BBox,
        random: &mut dyn RandomSource,
        probability: f32,
        x0: i32,
        y0: i32,
        z0: i32,
        x1: i32,
        y1: i32,
        z1: i32,
        edge: u16,
        fill: u16,
        skip_air: bool,
        has_to_be_inside: bool,
    ) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                for z in z0..=z1 {
                    if random.next_float().partial_cmp(&probability)
                        != Some(core::cmp::Ordering::Greater)
                        && (!skip_air || !blocks::is_air(self.get_block(region, x, y, z, chunk_bb)))
                        && (!has_to_be_inside || self.is_interior(region, x, y, z, chunk_bb))
                    {
                        if y != y0 && y != y1 && x != x0 && x != x1 && z != z0 && z != z1 {
                            self.place_block(region, fill, x, y, z, chunk_bb);
                        } else {
                            self.place_block(region, edge, x, y, z, chunk_bb);
                        }
                    }
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn maybe_generate_block<const N: usize>(
        &self,
        region: &mut FeatureRegion<N>,
        chunk_bb: &BBox,
        random: &mut dyn RandomSource,
        probability: f32,
        x: i32,
        y: i32,
        z: i32,
        state: u16,
    ) {
        if random.next_float() < probability {
            self.place_block(region, state, x, y, z, chunk_bb);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn generate_upper_half_sphere<const N: usize>(
        &self,
        region: &mut FeatureRegion<N>,
        chunk_bb: &BBox,
        x0: i32,
        y0: i32,
        z0: i32,
        x1: i32,
        y1: i32,
        z1: i32,
        fill: u16,
        skip_air: bool,
    ) {
        let diag_x = (x1 - x0 + 1) as f32;
        let diag_y = (y1 - y0 + 1) as f32;
        let diag_z = (z1 - z0 + 1) as f32;
        let cx = x0 as f32 + diag_x / 2.0;
        let cz = z0 as f32 + diag_z / 2.0;
        for y in y0..=y1 {
            let ny = (y - y0) as f32 / diag_y;
            for x in x0..=x1 {
                let nx = (x as f32 - cx) / (diag_x * 0.5);
                for z in z0..=z1 {
                    let nz = (z as f32 - cz) / (diag_z * 0.5);
                    if !skip_air || !blocks::is_air(self.get_block(region, x, y, z, chunk_bb)) {
                        let dist = nx * nx + ny * ny + nz * nz;
                        if dist <= 1.05 {
                            self.place_block(region, fill, x, y, z, chunk_bb);
                        }
                    }
                }
            }
        }
    }

    fn is_replaceable_by_structures(state: u16) -> bool {
        if blocks::is_air(state) || blocks::is_liquid(state) {
            return true;
        }
        matches!(
            blocks::block_name(state),
            "glow_lichen" | "seagrass" | "tall_seagrass"
        )
    }

    pub(crate) fn fill_column_down<const N: usize>(
        &self,
        region: &mut FeatureRegion<N>,
        state: u16,
        x: i32,
        start_y: i32,
        z: i32,
        chunk_bb: &BBox,
    ) {
        let mut pos = self.world_pos(x, start_y, z);
        if chunk_bb.is_inside_pos(pos) {
            while Self::is_replaceable_by_structures(region.get_block(pos.x, pos.y, pos.z))
                && pos.y > region.min_y + 1
            {
                let st = self.transformed_state(state);
                region.set_block_with_flags(pos.x, pos.y, pos.z, st, 2);
                pos.y -= 1;
            }
        }
    }

    fn reorient<const N: usize>(region: &FeatureRegion<N>, pos: Pos, state: u16) -> u16 {
        let mut solid_neighbor: Option<Direction> = None;
        let mut multiple = false;
        for dir in Direction::HORIZONTAL {
            let rp = pos.relative(dir);
            let s = region.get_block(rp.x, rp.y, rp.z);
            if blocks::block_name(s) == "chest" {
                return state;
            }
            if blocks::is_solid_render(s) {
                if solid_neighbor.is_some() {
                    solid_neighbor = None;
                    multiple = true;
                    break;
                }
                solid_neighbor = Some(dir);
            }
        }
        if multiple {
            solid_neighbor = None;
        }
        if let Some(d) = solid_neighbor {
            return blocks::with_property(state, "facing", dir_name(d.opposite()));
        }
        let mut lock = blocks::property(state, "facing")
            .and_then(|s| match s {
                "north" => Some(Direction::North),
                "south" => Some(Direction::South),
                "west" => Some(Direction::West),
                "east" => Some(Direction::East),
                _ => None,
            })
            .unwrap_or(Direction::North);
        let mut rp = pos.relative(lock);
        if blocks::is_solid_render(region.get_block(rp.x, rp.y, rp.z)) {
            lock = lock.opposite();
            rp = pos.relative(lock);
        }
        if blocks::is_solid_render(region.get_block(rp.x, rp.y, rp.z)) {
            lock = lock.clockwise();
            rp = pos.relative(lock);
        }
        if blocks::is_solid_render(region.get_block(rp.x, rp.y, rp.z)) {
            lock = lock.opposite();
        }
        blocks::with_property(state, "facing", dir_name(lock))
    }

    pub(crate) fn create_chest<const N: usize>(
        &self,
        region: &mut FeatureRegion<N>,
        chunk_bb: &BBox,
        random: &mut dyn RandomSource,
        pos: Pos,
        state: Option<u16>,
    ) -> bool {
        if chunk_bb.is_inside_pos(pos)
            && blocks::block_name(region.get_block(pos.x, pos.y, pos.z)) != "chest"
        {
            let chest_state = state.unwrap_or_else(|| {
                let base = blocks::default_state("chest");
                Self::reorient(region, pos, base)
            });
            region.set_block_with_flags(pos.x, pos.y, pos.z, chest_state, 2);
            random.next_long();
            true
        } else {
            false
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn create_chest_local<const N: usize>(
        &self,
        region: &mut FeatureRegion<N>,
        chunk_bb: &BBox,
        random: &mut dyn RandomSource,
        x: i32,
        y: i32,
        z: i32,
        state: Option<u16>,
    ) -> bool {
        let pos = self.world_pos(x, y, z);
        self.create_chest(region, chunk_bb, random, pos, state)
    }
}

pub(crate) fn dir_name(d: Direction) -> &'static str {
    match d {
        Direction::Down => "down",
        Direction::Up => "up",
        Direction::North => "north",
        Direction::South => "south",
        Direction::West => "west",
        Direction::East => "east",
    }
}

pub(crate) fn is_shape_check_block(state: u16) -> bool {
    matches!(
        blocks::block_name(state),
        "nether_brick_fence"
            | "torch"
            | "wall_torch"
            | "oak_fence"
            | "spruce_fence"
            | "dark_oak_fence"
            | "pale_oak_fence"
            | "acacia_fence"
            | "birch_fence"
            | "jungle_fence"
            | "ladder"
            | "iron_bars"
    )
}
