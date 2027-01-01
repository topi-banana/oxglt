//! Single-piece, template and small custom structure pieces.

use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::blocks::{self, Mirror, Rotation};
use crate::feature::region::{FeatureRegion, HeightmapType, Pos};
use crate::math::{Direction, RandomSource};

use super::bbox::BBox;
use super::piece_base::PieceBase;
use super::registry::{OceanRuinTemp, StructureRegistry};
use super::template::{block_ignore_structure, block_ignore_structure_and_air};
use super::template::{LiquidSettings, StructureProcessor};
use super::template_helper::{run_template_piece, TemplatePieceParams};

fn state(name: &str) -> u16 {
    blocks::default_state(name)
}

fn state_with(name: &str, props: &[(&str, &str)]) -> u16 {
    let mut st = blocks::default_state(name);
    for &(k, v) in props {
        st = blocks::set_property_opt(st, k, v);
    }
    st
}

// ---------------------------------------------------------------------------
// Buried treasure
// ---------------------------------------------------------------------------

pub struct BuriedTreasurePiece {
    pub(crate) base: PieceBase,
}

impl BuriedTreasurePiece {
    pub(crate) fn new(offset: Pos) -> Self {
        Self {
            base: PieceBase::new(
                BBox::new(offset.x, offset.y, offset.z, offset.x, offset.y, offset.z),
                None,
            ),
        }
    }

    pub(crate) fn post_process<const N: usize>(
        &mut self,
        region: &mut FeatureRegion<N>,
        random: &mut dyn RandomSource,
        chunk_bb: &BBox,
    ) {
        let bx = self.base.bbox.min_x;
        let bz = self.base.bbox.min_z;
        let mut y = region.get_height(HeightmapType::OceanFloorWg, bx, bz);
        let mut pos = Pos::new(bx, y, bz);
        while pos.y > region.min_y {
            let current = region.get_block(pos.x, pos.y, pos.z);
            let below_pos = pos.below();
            let below = region.get_block(below_pos.x, below_pos.y, below_pos.z);
            let below_name = blocks::block_name(below);
            if matches!(
                below_name,
                "sandstone" | "stone" | "andesite" | "granite" | "diorite"
            ) {
                let soft = if !blocks::is_air(current) && !is_liquid_block(current) {
                    current
                } else {
                    state("sand")
                };
                for dir in Direction::VALUES {
                    let rp = pos.relative(dir);
                    let rs = region.get_block(rp.x, rp.y, rp.z);
                    if blocks::is_air(rs) || is_liquid_block(rs) {
                        let brp = rp.below();
                        let brs = region.get_block(brp.x, brp.y, brp.z);
                        if (blocks::is_air(brs) || is_liquid_block(brs)) && dir != Direction::Up {
                            region.set_block_with_flags(rp.x, rp.y, rp.z, below, 3);
                        } else {
                            region.set_block_with_flags(rp.x, rp.y, rp.z, soft, 3);
                        }
                    }
                }
                self.base.bbox = BBox::new(pos.x, pos.y, pos.z, pos.x, pos.y, pos.z);
                self.base.create_chest(region, chunk_bb, random, pos, None);
                return;
            }
            y -= 1;
            pos.y = y;
        }
    }
}

fn is_liquid_block(state: u16) -> bool {
    matches!(blocks::block_name(state), "water" | "lava")
}

fn is_randomizable_container(state: u16) -> bool {
    matches!(
        blocks::block_name(state),
        "chest"
            | "trapped_chest"
            | "barrel"
            | "furnace"
            | "blast_furnace"
            | "smoker"
            | "dispenser"
            | "dropper"
            | "hopper"
            | "brewing_stand"
    )
}

// ---------------------------------------------------------------------------
// Swamp hut / ScatteredFeaturePiece helpers
// ---------------------------------------------------------------------------

pub(crate) fn update_average_ground_height<const N: usize>(
    base: &mut PieceBase,
    height_position: &mut i32,
    region: &FeatureRegion<N>,
    chunk_bb: &BBox,
    offset: i32,
) -> bool {
    if *height_position >= 0 {
        return true;
    }
    let mut total = 0i32;
    let mut count = 0i32;
    for z in base.bbox.min_z..=base.bbox.max_z {
        for x in base.bbox.min_x..=base.bbox.max_x {
            if chunk_bb.is_inside(x, 64, z) {
                total = total.wrapping_add(region.get_height(
                    HeightmapType::MotionBlockingNoLeaves,
                    x,
                    z,
                ));
                count += 1;
            }
        }
    }
    if count == 0 {
        return false;
    }
    *height_position = total / count;
    let dy = *height_position - base.bbox.min_y + offset;
    base.bbox = base.bbox.moved(0, dy, 0);
    true
}

pub(crate) fn update_height_position_to_lowest_ground_height<const N: usize>(
    base: &mut PieceBase,
    height_position: &mut i32,
    region: &FeatureRegion<N>,
    offset: i32,
) -> bool {
    if *height_position >= 0 {
        return true;
    }
    let mut lowest = region.min_y + region.height;
    let mut found = false;
    for z in base.bbox.min_z..=base.bbox.max_z {
        for x in base.bbox.min_x..=base.bbox.max_x {
            lowest = lowest.min(region.get_height(HeightmapType::MotionBlockingNoLeaves, x, z));
            found = true;
        }
    }
    if !found {
        return false;
    }
    *height_position = lowest;
    let dy = *height_position - base.bbox.min_y + offset;
    base.bbox = base.bbox.moved(0, dy, 0);
    true
}

pub(crate) fn horizontal_direction(random: &mut dyn RandomSource) -> Direction {
    Direction::HORIZONTAL[random.next_int_bound(4) as usize]
}

pub(crate) fn make_bounding_box(
    x: i32,
    y: i32,
    z: i32,
    direction: Direction,
    width: i32,
    height: i32,
    depth: i32,
) -> BBox {
    if direction.axis() == crate::math::Axis::Z {
        BBox::new(x, y, z, x + width - 1, y + height - 1, z + depth - 1)
    } else {
        BBox::new(x, y, z, x + depth - 1, y + height - 1, z + width - 1)
    }
}

pub struct SwampHutPiece {
    pub(crate) base: PieceBase,
    height_position: i32,
}

impl SwampHutPiece {
    pub(crate) fn new(random: &mut dyn RandomSource, west: i32, north: i32) -> Self {
        let dir = horizontal_direction(random);
        let bbox = make_bounding_box(west, 64, north, dir, 7, 7, 9);
        Self {
            base: PieceBase::new(bbox, Some(dir)),
            height_position: -1,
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
        let planks = state("spruce_planks");
        let log = state("oak_log");
        let b = &self.base;
        b.generate_box(region, chunk_bb, 1, 1, 1, 5, 1, 7, planks, planks, false);
        b.generate_box(region, chunk_bb, 1, 4, 2, 5, 4, 7, planks, planks, false);
        b.generate_box(region, chunk_bb, 2, 1, 0, 4, 1, 0, planks, planks, false);
        b.generate_box(region, chunk_bb, 2, 2, 2, 3, 3, 2, planks, planks, false);
        b.generate_box(region, chunk_bb, 1, 2, 3, 1, 3, 6, planks, planks, false);
        b.generate_box(region, chunk_bb, 5, 2, 3, 5, 3, 6, planks, planks, false);
        b.generate_box(region, chunk_bb, 2, 2, 7, 4, 2, 7, planks, planks, false);
        b.generate_box(region, chunk_bb, 2, 3, 7, 4, 3, 7, planks, planks, false);
        b.generate_box(region, chunk_bb, 1, 0, 2, 1, 3, 2, log, log, false);
        b.generate_box(region, chunk_bb, 5, 0, 2, 5, 3, 2, log, log, false);
        b.generate_box(region, chunk_bb, 1, 0, 7, 1, 3, 7, log, log, false);
        b.generate_box(region, chunk_bb, 5, 0, 7, 5, 3, 7, log, log, false);
        let fence = state("oak_fence");
        b.place_block(region, fence, 2, 3, 2, chunk_bb);
        b.place_block(region, fence, 3, 3, 7, chunk_bb);
        b.place_block(region, 0, 1, 3, 4, chunk_bb);
        b.place_block(region, 0, 5, 3, 4, chunk_bb);
        b.place_block(region, 0, 5, 3, 5, chunk_bb);
        b.place_block(region, state("potted_red_mushroom"), 1, 3, 5, chunk_bb);
        b.place_block(region, state("crafting_table"), 3, 2, 6, chunk_bb);
        b.place_block(region, state("cauldron"), 4, 2, 6, chunk_bb);
        b.place_block(region, fence, 1, 2, 1, chunk_bb);
        b.place_block(region, fence, 5, 2, 1, chunk_bb);
        let north_stairs = state_with("spruce_stairs", &[("facing", "north")]);
        let east_stairs = state_with("spruce_stairs", &[("facing", "east")]);
        let west_stairs = state_with("spruce_stairs", &[("facing", "west")]);
        let south_stairs = state_with("spruce_stairs", &[("facing", "south")]);
        b.generate_box(
            region,
            chunk_bb,
            0,
            4,
            1,
            6,
            4,
            1,
            north_stairs,
            north_stairs,
            false,
        );
        b.generate_box(
            region,
            chunk_bb,
            0,
            4,
            2,
            0,
            4,
            7,
            east_stairs,
            east_stairs,
            false,
        );
        b.generate_box(
            region,
            chunk_bb,
            6,
            4,
            2,
            6,
            4,
            7,
            west_stairs,
            west_stairs,
            false,
        );
        b.generate_box(
            region,
            chunk_bb,
            0,
            4,
            8,
            6,
            4,
            8,
            south_stairs,
            south_stairs,
            false,
        );
        b.place_block(
            region,
            state_with(
                "spruce_stairs",
                &[("facing", "north"), ("shape", "outer_right")],
            ),
            0,
            4,
            1,
            chunk_bb,
        );
        b.place_block(
            region,
            state_with(
                "spruce_stairs",
                &[("facing", "north"), ("shape", "outer_left")],
            ),
            6,
            4,
            1,
            chunk_bb,
        );
        b.place_block(
            region,
            state_with(
                "spruce_stairs",
                &[("facing", "south"), ("shape", "outer_left")],
            ),
            0,
            4,
            8,
            chunk_bb,
        );
        b.place_block(
            region,
            state_with(
                "spruce_stairs",
                &[("facing", "south"), ("shape", "outer_right")],
            ),
            6,
            4,
            8,
            chunk_bb,
        );
        let mut z = 2;
        while z <= 7 {
            let mut x = 1;
            while x <= 5 {
                b.fill_column_down(region, log, x, -1, z, chunk_bb);
                x += 4;
            }
            z += 5;
        }
        let _ = random;
    }
}

// ---------------------------------------------------------------------------
// Igloo
// ---------------------------------------------------------------------------

pub struct IglooPiece {
    pub(crate) base: PieceBase,
    template_name: String,
    template_position: Pos,
    rotation: Rotation,
}

impl IglooPiece {
    fn new(template_location: &str, position: Pos, rotation: Rotation, depth: i32) -> Self {
        let name = template_location
            .strip_prefix("minecraft:")
            .unwrap_or(template_location)
            .to_string();
        let _pivot = igloo_pivot(&name);
        let offset = igloo_offset(&name);
        let pos = position
            .offset(offset.x, offset.y, offset.z)
            .offset(0, -depth, 0);
        // Template bbox computed from template size.
        // Note: actual template size lookup happens at construction time via a
        // temporary empty template fallback; caller passes size via `new_with_size`.
        Self {
            base: PieceBase::new(
                BBox::new(pos.x, pos.y, pos.z, pos.x, pos.y, pos.z),
                Some(Direction::North),
            ),
            template_name: name,
            template_position: pos,
            rotation,
        }
    }

    pub(crate) fn new_with_registry(
        registry: &StructureRegistry,
        template_location: &str,
        position: Pos,
        rotation: Rotation,
        depth: i32,
    ) -> Self {
        let mut p = Self::new(template_location, position, rotation, depth);
        let template = registry.templates.get_or_empty(&p.template_name);
        let pivot = igloo_pivot(&p.template_name);
        p.base.bbox = template.get_bounding_box(p.template_position, rotation, pivot, Mirror::None);
        p
    }

    pub(crate) fn post_process<const N: usize>(
        &mut self,
        region: &mut FeatureRegion<N>,
        registry: &StructureRegistry,
        random: &mut dyn RandomSource,
        chunk_bb: &BBox,
        reference_pos: Pos,
        world_seed: i64,
    ) {
        let template_location = self.template_name.clone();
        let rotation = self.rotation;
        let pivot = igloo_pivot(&template_location);
        let offset = igloo_offset(&template_location);
        let rel = Pos::new(3 - offset.x, 0, -offset.z);
        let entrance = self.template_position.offset(
            super::template::transform_pos(rel, Mirror::None, rotation, pivot).x,
            0,
            super::template::transform_pos(rel, Mirror::None, rotation, pivot).z,
        );
        let height = region.get_height(HeightmapType::WorldSurfaceWg, entrance.x, entrance.z);
        let old_pos = self.template_position;
        self.template_position.y += height - 90 - 1;
        let mut params = TemplatePieceParams {
            template_name: template_location.clone(),
            position: self.template_position,
            rotation,
            mirror: Mirror::None,
            pivot,
            processors: alloc::vec![block_ignore_structure()],
            liquid_settings: LiquidSettings::IgnoreWaterlogging,
            known_shape: false,
            bounding_box: self.base.bbox,
        };
        run_template_piece(
            &mut params,
            region,
            registry,
            random,
            chunk_bb,
            reference_pos,
            world_seed,
            |region, marker, pos, random| {
                if marker == "chest" {
                    region.set_block_with_flags(pos.x, pos.y, pos.z, 0, 3);
                    let below = pos.below();
                    let bs = region.get_block(below.x, below.y, below.z);
                    if blocks::block_name(bs) == "chest" {
                        random.next_long();
                    }
                }
            },
        );
        self.base.bbox = params.bounding_box;
        if template_location == "igloo/top" {
            let rel2 = Pos::new(3, 0, 5);
            let trap_rel = super::template::transform_pos(rel2, Mirror::None, rotation, pivot);
            let trap = self
                .template_position
                .offset(trap_rel.x, trap_rel.y, trap_rel.z);
            let bp = trap.below();
            let below_state = region.get_block(bp.x, bp.y, bp.z);
            if !blocks::is_air(below_state) && blocks::block_name(below_state) != "ladder" {
                region.set_block_with_flags(trap.x, trap.y, trap.z, state("snow_block"), 3);
            }
        }
        self.template_position = old_pos;
    }
}

fn igloo_pivot(name: &str) -> Pos {
    match name {
        "igloo/top" => Pos::new(3, 5, 5),
        "igloo/middle" => Pos::new(1, 3, 1),
        _ => Pos::new(3, 6, 7),
    }
}

fn igloo_offset(name: &str) -> Pos {
    match name {
        "igloo/top" => Pos::new(0, 0, 0),
        "igloo/middle" => Pos::new(2, -3, 4),
        _ => Pos::new(0, -3, -2),
    }
}

// ---------------------------------------------------------------------------
// Shipwreck
// ---------------------------------------------------------------------------

const SHIPWRECK_PIVOT: Pos = Pos::new(4, 0, 15);

pub struct ShipwreckPiece {
    pub(crate) base: PieceBase,
    template_name: String,
    template_position: Pos,
    rotation: Rotation,
    is_beached: bool,
    height_adjusted: bool,
}

impl ShipwreckPiece {
    pub(crate) fn new_with_registry(
        registry: &StructureRegistry,
        template_location: &str,
        position: Pos,
        rotation: Rotation,
        is_beached: bool,
    ) -> Self {
        let name = template_location
            .strip_prefix("minecraft:")
            .unwrap_or(template_location)
            .to_string();
        let template = registry.templates.get_or_empty(&name);
        let bbox = template.get_bounding_box(position, rotation, SHIPWRECK_PIVOT, Mirror::None);
        Self {
            base: PieceBase::new(bbox, Some(Direction::North)),
            template_name: name,
            template_position: position,
            rotation,
            is_beached,
            height_adjusted: false,
        }
    }

    fn template_size(&self, registry: &StructureRegistry) -> [i32; 3] {
        registry.templates.get_or_empty(&self.template_name).size
    }

    pub(crate) fn is_too_big(&self, registry: &StructureRegistry) -> bool {
        let s = self.template_size(registry);
        s[0] > 32 || s[1] > 32
    }

    pub(crate) fn adjust_position_height(&mut self, new_height: i32) {
        self.height_adjusted = true;
        self.template_position.y = new_height;
    }

    pub(crate) fn calculate_beached_position(
        &self,
        registry: &StructureRegistry,
        min_y: i32,
        random: &mut dyn RandomSource,
    ) -> i32 {
        let s = self.template_size(registry);
        min_y - s[1] / 2 - random.next_int_bound(3)
    }

    pub(crate) fn post_process<const N: usize>(
        &mut self,
        region: &mut FeatureRegion<N>,
        registry: &StructureRegistry,
        random: &mut dyn RandomSource,
        chunk_bb: &BBox,
        reference_pos: Pos,
        world_seed: i64,
    ) {
        if !self.height_adjusted && !self.is_too_big(registry) {
            let mut min_y = region.min_y + region.height;
            let mut mean = 0i32;
            let size = self.template_size(registry);
            let hm = if self.is_beached {
                HeightmapType::WorldSurfaceWg
            } else {
                HeightmapType::OceanFloorWg
            };
            let base_size = size[0] * size[2];
            if base_size == 0 {
                mean = region.get_height(hm, self.template_position.x, self.template_position.z);
            } else {
                let corner = self.template_position.offset(size[0] - 1, 0, size[2] - 1);
                for px in
                    self.template_position.x.min(corner.x)..=self.template_position.x.max(corner.x)
                {
                    for pz in self.template_position.z.min(corner.z)
                        ..=self.template_position.z.max(corner.z)
                    {
                        // BlockPos.betweenClosed with same Y iterates x outer, y middle, z inner;
                        // y is single value here.
                        let h = region.get_height(hm, px, pz);
                        mean = mean.wrapping_add(h);
                        min_y = min_y.min(h);
                    }
                }
                mean /= base_size;
            }
            let pos_y = if self.is_beached {
                self.calculate_beached_position(registry, min_y, random)
            } else {
                mean
            };
            self.adjust_position_height(pos_y);
        }
        let mut params = TemplatePieceParams {
            template_name: self.template_name.clone(),
            position: self.template_position,
            rotation: self.rotation,
            mirror: Mirror::None,
            pivot: SHIPWRECK_PIVOT,
            processors: alloc::vec![block_ignore_structure_and_air()],
            liquid_settings: LiquidSettings::ApplyWaterlogging,
            known_shape: false,
            bounding_box: self.base.bbox,
        };
        run_template_piece(
            &mut params,
            region,
            registry,
            random,
            chunk_bb,
            reference_pos,
            world_seed,
            |region, marker, pos, random| {
                if matches!(marker, "map_chest" | "treasure_chest" | "supply_chest") {
                    let below = pos.below();
                    let bs = region.get_block(below.x, below.y, below.z);
                    if is_randomizable_container(bs) {
                        random.next_long();
                    }
                }
            },
        );
        self.base.bbox = params.bounding_box;
    }
}

// ---------------------------------------------------------------------------
// Ocean ruin
// ---------------------------------------------------------------------------

pub struct OceanRuinPiece {
    pub(crate) base: PieceBase,
    template_name: String,
    template_position: Pos,
    rotation: Rotation,
    integrity: f32,
    biome_temp: OceanRuinTemp,
    is_large: bool,
}

impl OceanRuinPiece {
    pub(crate) fn new_with_registry(
        registry: &StructureRegistry,
        template_location: &str,
        position: Pos,
        rotation: Rotation,
        integrity: f32,
        biome_temp: OceanRuinTemp,
        is_large: bool,
    ) -> Self {
        let name = template_location
            .strip_prefix("minecraft:")
            .unwrap_or(template_location)
            .to_string();
        let template = registry.templates.get_or_empty(&name);
        let bbox = template.get_bounding_box(position, rotation, Pos::new(0, 0, 0), Mirror::None);
        Self {
            base: PieceBase::new(bbox, Some(Direction::North)),
            template_name: name,
            template_position: position,
            rotation,
            integrity,
            biome_temp,
            is_large,
        }
    }

    fn make_settings_processors(&self) -> Vec<StructureProcessor> {
        let suspicious = if self.biome_temp == OceanRuinTemp::Cold {
            StructureProcessor::Capped {
                delegate: alloc::boxed::Box::new(StructureProcessor::Rule(alloc::vec![
                    super::template::ProcessorRule {
                        input_predicate: crate::feature::placement::RuleTest::BlockMatch(
                            blocks::block_name_index("gravel").unwrap_or(0) as u16,
                        ),
                        location_predicate: crate::feature::placement::RuleTest::AlwaysTrue,
                        position_predicate: super::template::PosRuleTest::AlwaysTrue,
                        output_state: state("suspicious_gravel"),
                    }
                ])),
                limit: crate::feature::placement::IntProvider::Constant(5),
            }
        } else {
            StructureProcessor::Capped {
                delegate: alloc::boxed::Box::new(StructureProcessor::Rule(alloc::vec![
                    super::template::ProcessorRule {
                        input_predicate: crate::feature::placement::RuleTest::BlockMatch(
                            blocks::block_name_index("sand").unwrap_or(0) as u16,
                        ),
                        location_predicate: crate::feature::placement::RuleTest::AlwaysTrue,
                        position_predicate: super::template::PosRuleTest::AlwaysTrue,
                        output_state: state("suspicious_sand"),
                    }
                ])),
                limit: crate::feature::placement::IntProvider::Constant(5),
            }
        };
        alloc::vec![
            StructureProcessor::BlockRot {
                integrity: self.integrity,
                rottable: None
            },
            block_ignore_structure_and_air(),
            suspicious,
        ]
    }

    pub(crate) fn post_process<const N: usize>(
        &mut self,
        region: &mut FeatureRegion<N>,
        registry: &StructureRegistry,
        random: &mut dyn RandomSource,
        chunk_bb: &BBox,
        reference_pos: Pos,
        world_seed: i64,
    ) {
        let template = registry.templates.get_or_empty(&self.template_name);
        let height = region.get_height(
            HeightmapType::OceanFloorWg,
            self.template_position.x,
            self.template_position.z,
        );
        self.template_position.y = height;
        let rel = Pos::new(template.size[0] - 1, 0, template.size[2] - 1);
        let corner_rel =
            super::template::transform_pos(rel, Mirror::None, self.rotation, Pos::new(0, 0, 0));
        let corner = self
            .template_position
            .offset(corner_rel.x, corner_rel.y, corner_rel.z);
        self.template_position.y = self.get_height(region, self.template_position, corner);
        let processors = self.make_settings_processors();
        let mut params = TemplatePieceParams {
            template_name: self.template_name.clone(),
            position: self.template_position,
            rotation: self.rotation,
            mirror: Mirror::None,
            pivot: Pos::new(0, 0, 0),
            processors,
            liquid_settings: LiquidSettings::ApplyWaterlogging,
            known_shape: false,
            bounding_box: self.base.bbox,
        };
        let is_large = self.is_large;
        let sea_level = region.min_y + 127; // overwritten below via context? use 63
        let _ = sea_level;
        run_template_piece(
            &mut params,
            region,
            registry,
            random,
            chunk_bb,
            reference_pos,
            world_seed,
            |region, marker, pos, random| {
                if marker == "chest" {
                    let fluid = region.get_fluid(pos.x, pos.y, pos.z);
                    let chest = state_with(
                        "chest",
                        &[(
                            "waterlogged",
                            if fluid.is_water() { "true" } else { "false" },
                        )],
                    );
                    region.set_block_with_flags(pos.x, pos.y, pos.z, chest, 2);
                    random.next_long();
                } else if marker == "drowned" {
                    if pos.y > 63 {
                        region.set_block_with_flags(pos.x, pos.y, pos.z, 0, 2);
                    } else {
                        region.set_block_with_flags(pos.x, pos.y, pos.z, state("water"), 2);
                    }
                }
                let _ = is_large;
            },
        );
        self.base.bbox = params.bounding_box;
    }

    fn get_height<const N: usize>(&self, region: &FeatureRegion<N>, pos: Pos, corner: Pos) -> i32 {
        let mut new_y = pos.y;
        let mut min_y = 512i32;
        let top_y = pos.y - 1;
        let mut area = 0i32;
        for x in pos.x.min(corner.x)..=pos.x.max(corner.x) {
            for z in pos.z.min(corner.z)..=pos.z.max(corner.z) {
                let mut floor_y = pos.y - 1;
                let mut temp_state = region.get_block(x, floor_y, z);
                let mut temp_fluid = blocks::fluid_state(temp_state);
                while (blocks::is_air(temp_state)
                    || temp_fluid.is_water()
                    || blocks::is_in_tag(temp_state, "ice"))
                    && floor_y > region.min_y + 1
                {
                    floor_y -= 1;
                    temp_state = region.get_block(x, floor_y, z);
                    temp_fluid = blocks::fluid_state(temp_state);
                }
                min_y = min_y.min(floor_y);
                if floor_y < top_y - 2 {
                    area += 1;
                }
            }
        }
        let width = (pos.x - corner.x).abs();
        if top_y - min_y > 2 && area > width - 2 {
            new_y = min_y + 1;
        }
        new_y
    }
}

// ---------------------------------------------------------------------------
// Ruined portal
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
pub struct RuinedPortalPieceData {
    pub(crate) cold: bool,
    pub(crate) mossiness: f32,
    pub(crate) air_pocket: bool,
    pub(crate) overgrown: bool,
    pub(crate) vines: bool,
    pub(crate) replace_with_blackstone: bool,
}

pub struct RuinedPortalPiece {
    pub(crate) base: PieceBase,
    template_name: String,
    template_position: Pos,
    rotation: Rotation,
    mirror: Mirror,
    pivot: Pos,
    placement: super::registry::RuinedPortalPlacement,
    props: RuinedPortalPieceData,
}

impl RuinedPortalPiece {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new_with_registry(
        registry: &StructureRegistry,
        template_location: &str,
        template_position: Pos,
        rotation: Rotation,
        mirror: Mirror,
        pivot: Pos,
        placement: super::registry::RuinedPortalPlacement,
        props: RuinedPortalPieceData,
    ) -> Self {
        let name = template_location
            .strip_prefix("minecraft:")
            .unwrap_or(template_location)
            .to_string();
        let template = registry.templates.get_or_empty(&name);
        let bbox = template.get_bounding_box(template_position, rotation, pivot, mirror);
        Self {
            base: PieceBase::new(bbox, Some(Direction::North)),
            template_name: name,
            template_position,
            rotation,
            mirror,
            pivot,
            placement,
            props,
        }
    }

    fn processors(&self) -> Vec<StructureProcessor> {
        use super::template::ProcessorRule;
        use crate::feature::config::{BlockSet, BlockSetEntry};
        use crate::feature::placement::{IntProvider, RuleTest};
        let ignore = if self.props.air_pocket {
            block_ignore_structure()
        } else {
            block_ignore_structure_and_air()
        };
        let mut rules = Vec::new();
        rules.push(ProcessorRule {
            input_predicate: RuleTest::RandomBlockMatch {
                block: blocks::block_name_index("gold_block").unwrap_or(0) as u16,
                probability: 0.3,
            },
            location_predicate: RuleTest::AlwaysTrue,
            position_predicate: super::template::PosRuleTest::AlwaysTrue,
            output_state: 0,
        });
        let lava_rule = if self.placement == super::registry::RuinedPortalPlacement::OnOceanFloor {
            ProcessorRule {
                input_predicate: RuleTest::BlockMatch(
                    blocks::block_name_index("lava").unwrap_or(0) as u16,
                ),
                location_predicate: RuleTest::AlwaysTrue,
                position_predicate: super::template::PosRuleTest::AlwaysTrue,
                output_state: state("magma_block"),
            }
        } else if self.props.cold {
            ProcessorRule {
                input_predicate: RuleTest::BlockMatch(
                    blocks::block_name_index("lava").unwrap_or(0) as u16,
                ),
                location_predicate: RuleTest::AlwaysTrue,
                position_predicate: super::template::PosRuleTest::AlwaysTrue,
                output_state: state("netherrack"),
            }
        } else {
            ProcessorRule {
                input_predicate: RuleTest::RandomBlockMatch {
                    block: blocks::block_name_index("lava").unwrap_or(0) as u16,
                    probability: 0.2,
                },
                location_predicate: RuleTest::AlwaysTrue,
                position_predicate: super::template::PosRuleTest::AlwaysTrue,
                output_state: state("magma_block"),
            }
        };
        rules.push(lava_rule);
        if !self.props.cold {
            rules.push(ProcessorRule {
                input_predicate: RuleTest::RandomBlockMatch {
                    block: blocks::block_name_index("netherrack").unwrap_or(0) as u16,
                    probability: 0.07,
                },
                location_predicate: RuleTest::AlwaysTrue,
                position_predicate: super::template::PosRuleTest::AlwaysTrue,
                output_state: state("magma_block"),
            });
        }
        let _ = IntProvider::Constant(0);
        let mut out = alloc::vec![
            ignore,
            StructureProcessor::Rule(rules),
            StructureProcessor::BlockAge {
                mossiness: self.props.mossiness
            },
            StructureProcessor::ProtectedBlocks(BlockSet::Selectors(alloc::vec![
                BlockSetEntry::Tag("features_cannot_replace".to_string(),)
            ])),
            StructureProcessor::LavaSubmerged,
        ];
        if self.props.replace_with_blackstone {
            out.push(StructureProcessor::BlackstoneReplace);
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn post_process<const N: usize>(
        &mut self,
        region: &mut FeatureRegion<N>,
        registry: &StructureRegistry,
        random: &mut dyn RandomSource,
        chunk_bb: &BBox,
        reference_pos: Pos,
        world_seed: i64,
        level_random: &mut dyn RandomSource,
    ) {
        let template = registry.templates.get_or_empty(&self.template_name);
        let full_bbox = template.get_bounding_box(
            self.template_position,
            self.rotation,
            self.pivot,
            self.mirror,
        );
        if chunk_bb.is_inside_pos(full_bbox.center()) {
            let mut expanded = *chunk_bb;
            expanded.encapsulate(&full_bbox);
            let processors = self.processors();
            let mut params = TemplatePieceParams {
                template_name: self.template_name.clone(),
                position: self.template_position,
                rotation: self.rotation,
                mirror: self.mirror,
                pivot: self.pivot,
                processors,
                liquid_settings: LiquidSettings::ApplyWaterlogging,
                known_shape: false,
                bounding_box: self.base.bbox,
            };
            run_template_piece(
                &mut params,
                region,
                registry,
                random,
                &expanded,
                reference_pos,
                world_seed,
                |_, _, _, _| {},
            );
            self.base.bbox = params.bounding_box;
            self.spread_netherrack(random, region);
            self.add_netherrack_drip_columns_below_portal(random, region);
            if self.props.vines || self.props.overgrown {
                let bb = self.base.bbox;
                for z in bb.min_z..=bb.max_z {
                    for y in bb.min_y..=bb.max_y {
                        for x in bb.min_x..=bb.max_x {
                            let pos = Pos::new(x, y, z);
                            if self.props.vines {
                                self.maybe_add_vines(random, region, pos);
                            }
                            if self.props.overgrown {
                                self.maybe_add_leaves_above(random, region, pos);
                            }
                        }
                    }
                }
            }
        }
        let _ = level_random;
    }

    fn heightmap(&self) -> HeightmapType {
        if self.placement == super::registry::RuinedPortalPlacement::OnOceanFloor {
            HeightmapType::OceanFloorWg
        } else {
            HeightmapType::WorldSurfaceWg
        }
    }

    fn maybe_add_vines<const N: usize>(
        &self,
        random: &mut dyn RandomSource,
        region: &mut FeatureRegion<N>,
        pos: Pos,
    ) {
        let cur = region.get_block(pos.x, pos.y, pos.z);
        if !blocks::is_air(cur) && blocks::block_name(cur) != "vine" {
            let dir = Direction::HORIZONTAL[random.next_int_bound(4) as usize];
            let np = pos.relative(dir);
            let ns = region.get_block(np.x, np.y, np.z);
            if blocks::is_air(ns) && blocks::has_full_collision_face(cur, dir) {
                let st = blocks::set_property_opt(
                    state("vine"),
                    super::piece_base::dir_name(dir.opposite()),
                    "true",
                );
                region.set_block_with_flags(np.x, np.y, np.z, st, 3);
            }
        }
    }

    fn maybe_add_leaves_above<const N: usize>(
        &self,
        random: &mut dyn RandomSource,
        region: &mut FeatureRegion<N>,
        pos: Pos,
    ) {
        if random.next_float() < 0.5
            && blocks::block_name(region.get_block(pos.x, pos.y, pos.z)) == "netherrack"
            && blocks::is_air(region.get_block(pos.x, pos.y + 1, pos.z))
        {
            let st = state_with("jungle_leaves", &[("persistent", "true")]);
            region.set_block_with_flags(pos.x, pos.y + 1, pos.z, st, 3);
        }
    }

    fn add_netherrack_drip_columns_below_portal<const N: usize>(
        &self,
        random: &mut dyn RandomSource,
        region: &mut FeatureRegion<N>,
    ) {
        let bb = self.base.bbox;
        for x in bb.min_x + 1..bb.max_x {
            for z in bb.min_z + 1..bb.max_z {
                let pos = Pos::new(x, bb.min_y, z);
                if blocks::block_name(region.get_block(pos.x, pos.y, pos.z)) == "netherrack" {
                    self.add_netherrack_drip_column(random, region, Pos::new(x, bb.min_y - 1, z));
                }
            }
        }
    }

    fn add_netherrack_drip_column<const N: usize>(
        &self,
        random: &mut dyn RandomSource,
        region: &mut FeatureRegion<N>,
        mut pos: Pos,
    ) {
        self.place_netherrack_or_magma(random, region, pos);
        let mut remaining = 8;
        while remaining > 0 && random.next_float() < 0.5 {
            pos.y -= 1;
            remaining -= 1;
            self.place_netherrack_or_magma(random, region, pos);
        }
    }

    fn spread_netherrack<const N: usize>(
        &self,
        random: &mut dyn RandomSource,
        region: &mut FeatureRegion<N>,
    ) {
        let follow_ground_surface = self.placement
            == super::registry::RuinedPortalPlacement::OnLandSurface
            || self.placement == super::registry::RuinedPortalPlacement::OnOceanFloor;
        let center = self.base.bbox.center();
        let center_x = center.x;
        let center_z = center.z;
        let probs: [f32; 14] = [
            1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 1.0, 0.9, 0.9, 0.8, 0.7, 0.6, 0.4, 0.2,
        ];
        let max_distance = probs.len() as i32;
        let average_width = (self.base.bbox.x_span() + self.base.bbox.z_span()) / 2;
        let adjustment = random.next_int_bound((8 - average_width / 2).max(1));
        let hm = self.heightmap();
        for x in (center_x - max_distance)..=(center_x + max_distance) {
            for z in (center_z - max_distance)..=(center_z + max_distance) {
                let distance = (x - center_x).abs() + (z - center_z).abs();
                let adjusted = 0.max(distance + adjustment);
                if adjusted < max_distance {
                    let probability = probs[adjusted as usize];
                    if random.next_double() < probability as f64 {
                        let surface_y = region.get_height(hm, x, z) - 1;
                        let y = if follow_ground_surface {
                            surface_y
                        } else {
                            self.base.bbox.min_y.min(surface_y)
                        };
                        let pos = Pos::new(x, y, z);
                        if (y - self.base.bbox.min_y).abs() <= 3 {
                            let st = region.get_block(pos.x, pos.y, pos.z);
                            if self.can_be_replaced(st) {
                                self.place_netherrack_or_magma(random, region, pos);
                                if self.props.overgrown {
                                    self.maybe_add_leaves_above(random, region, pos);
                                }
                                self.add_netherrack_drip_column(
                                    random,
                                    region,
                                    Pos::new(x, y - 1, z),
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    fn can_be_replaced(&self, state: u16) -> bool {
        blocks::block_name(state) != "air"
            && blocks::block_name(state) != "obsidian"
            && !blocks::is_in_tag(state, "features_cannot_replace")
            && (self.placement == super::registry::RuinedPortalPlacement::InNether
                || blocks::block_name(state) != "lava")
    }

    fn place_netherrack_or_magma<const N: usize>(
        &self,
        random: &mut dyn RandomSource,
        region: &mut FeatureRegion<N>,
        pos: Pos,
    ) {
        let st = region.get_block(pos.x, pos.y, pos.z);
        if self.can_be_replaced(st) {
            let new_state = if !self.props.cold && random.next_float() < 0.07 {
                state("magma_block")
            } else {
                state("netherrack")
            };
            region.set_block_with_flags(pos.x, pos.y, pos.z, new_state, 3);
        }
    }
}
