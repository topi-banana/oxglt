//! Additional vanilla 26.4.1 feature implementations.

use alloc::vec::Vec;

use crate::blocks;
use crate::math::Direction;
use crate::math::{
    clamp_f32, clamp_i32, clamped_map_f32, clamped_map_f64, mth_cos, mth_cos_f32, mth_sin,
    mth_sin_f32, random_between_f32, sqrt_f32, RandomSource,
};
use crate::noise::SimplexNoise;

use super::config::{
    FeatureRegistry, GeodeBlocks, GeodeCrack, GeodeLayers, PlacedFeature, SpeleothemPlacementMode,
};
use super::features::place_placed_feature;
use super::placement::{
    random_between_inclusive, BlockPredicate, CaveSurface, FloatProvider, IntProvider,
};
use super::region::{FeatureRegion, HeightmapType, Pos};
use super::template::{
    get_zero_position_with_transform, lookup_template, place_template_in_region,
    template_bounding_box, template_size_rotated, BoundingBox, PlaceSettings, TemplateEntry,
    TemplateProcessor,
};
use super::tree::{shuffle, JavaPosSet};

#[inline]
fn block_index(state: u16) -> u16 {
    blocks::block_name_index_for_state(state)
}

#[inline]
fn same_block(a: u16, b: u16) -> bool {
    block_index(a) == block_index(b)
}

fn default_state_of_block(state: u16) -> u16 {
    blocks::default_state(blocks::block_name(state))
}

// ---------------------------------------------------------------------------
// Template / coral features
// ---------------------------------------------------------------------------

pub(crate) fn place_template_feature<const N: usize>(
    entries: &[(i32, TemplateEntry)],
    processors: &[TemplateProcessor],
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    let total: i32 = entries.iter().map(|(w, _)| *w).sum();
    if total <= 0 || entries.is_empty() {
        return false;
    }
    let mut pick = random.next_int_bound(total);
    let mut entry = &entries[entries.len() - 1].1;
    for (w, e) in entries {
        pick -= *w;
        if pick < 0 {
            entry = e;
            break;
        }
    }
    let rotation = entry.rotations[random.next_int_bound(entry.rotations.len() as i32) as usize];
    let template = match lookup_template(entry) {
        Some(t) => t,
        None => return false,
    };
    let size = template.size;
    let dir_x = rotation.rotate_direction(Direction::West);
    let dir_z = rotation.rotate_direction(Direction::North);
    let off_x = dir_x.step_x() * (size[0] / 2) + dir_x.step_z() * (size[0] / 2);
    // Build full 3D offset from the rotated negative axes.
    let mut dx = 0;
    let mut dy = 0;
    let mut dz = 0;
    let half_x = size[0] / 2;
    let half_z = size[2] / 2;
    dx += dir_x.step_x() * half_x;
    dy += dir_x.step_y() * half_x;
    dz += dir_x.step_z() * half_x;
    dx += dir_z.step_x() * half_z;
    dy += dir_z.step_y() * half_z;
    dz += dir_z.step_z() * half_z;
    let _ = off_x;
    let pos = origin.offset(dx, dy, dz);
    let mut settings = PlaceSettings::new(random, rotation);
    settings.processors = processors.to_vec();
    place_template_in_region(template, pos, region, &mut settings)
}

pub(crate) fn place_coral_tree<const N: usize>(
    feature: &PlacedFeature,
    registry: &FeatureRegistry,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
    simplex: &SimplexNoise,
) -> bool {
    let mut pos = origin;
    let trunk_height = random.next_int_bound(3) + 1;
    for _ in 0..trunk_height {
        if !place_placed_feature(feature, registry, region, random, pos, None, simplex) {
            return true;
        }
        pos.y += 1;
    }
    let trunk_top = pos;
    let n_branches = random.next_int_bound(3) + 2;
    let mut directions = Direction::HORIZONTAL;
    shuffle(&mut directions, random);
    for &branch_dir in directions.iter().take(n_branches as usize) {
        pos = trunk_top;
        pos = pos.relative(branch_dir);
        let branch_height = random.next_int_bound(5) + 2;
        let mut segment_length = 0;
        for j in 0..branch_height {
            if !place_placed_feature(feature, registry, region, random, pos, None, simplex) {
                break;
            }
            segment_length += 1;
            pos.y += 1;
            if j == 0 || (segment_length >= 2 && random.next_float() < 0.25) {
                pos = pos.relative(branch_dir);
                segment_length = 0;
            }
        }
    }
    true
}

pub(crate) fn place_coral_claw<const N: usize>(
    feature: &PlacedFeature,
    registry: &FeatureRegistry,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
    simplex: &SimplexNoise,
) -> bool {
    if !place_placed_feature(feature, registry, region, random, origin, None, simplex) {
        return false;
    }
    let claw_direction = Direction::HORIZONTAL[random.next_int_bound(4) as usize];
    let n_branches = random.next_int_bound(2) + 2;
    let clockwise = claw_direction.clockwise();
    let counter = claw_direction.counter_clockwise();
    let mut possible = [claw_direction, clockwise, counter];
    shuffle(&mut possible, random);
    for &branch_direction in possible.iter().take(n_branches as usize) {
        let mut pos = origin;
        let sideway_length = random.next_int_bound(2) + 1;
        pos = pos.relative(branch_direction);

        let (segment_direction, inway_length) = if branch_direction == claw_direction {
            (claw_direction, random.next_int_bound(3) + 2)
        } else {
            pos.y += 1;
            let choices = [branch_direction, Direction::Up];
            (
                choices[random.next_int_bound(2) as usize],
                random.next_int_bound(3) + 3,
            )
        };
        for _ in 0..sideway_length {
            if !place_placed_feature(feature, registry, region, random, pos, None, simplex) {
                break;
            }
            pos = pos.relative(segment_direction);
        }
        pos = pos.relative(segment_direction.opposite());
        pos.y += 1;
        for _ in 0..inway_length {
            pos = pos.relative(claw_direction);
            if !place_placed_feature(feature, registry, region, random, pos, None, simplex) {
                break;
            }
            if random.next_float() < 0.25 {
                pos.y += 1;
            }
        }
    }
    true
}

// ---------------------------------------------------------------------------
// Vegetation patch
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub(crate) fn place_vegetation_patch<const N: usize>(
    replaceable: &super::config::BlockSet,
    ground_state: &super::providers::StateProvider,
    vegetation_feature: &PlacedFeature,
    surface: CaveSurface,
    depth: &IntProvider,
    extra_bottom_block_chance: f32,
    vertical_range: i32,
    vegetation_chance: f32,
    xz_radius: &IntProvider,
    extra_edge_column_chance: f32,
    waterlogged: bool,
    registry: &FeatureRegistry,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
    simplex: &SimplexNoise,
) -> bool {
    let x_radius = xz_radius.sample(random) + 1;
    let z_radius = xz_radius.sample(random) + 1;
    let surface_set = place_ground_patch(
        region,
        random,
        origin,
        replaceable,
        x_radius,
        z_radius,
        ground_state,
        surface,
        depth,
        extra_bottom_block_chance,
        vertical_range,
        extra_edge_column_chance,
    );
    let final_surface = if waterlogged {
        waterlogged_ground_patch(region, &surface_set)
    } else {
        surface_set
    };
    for surface_pos in final_surface.iter_vec() {
        if vegetation_chance > 0.0 && random.next_float() < vegetation_chance {
            if waterlogged {
                // WaterloggedVegetationPatchFeature.placeVegetation
                if base_place_vegetation(
                    vegetation_feature,
                    registry,
                    region,
                    random,
                    Pos::new(surface_pos.x, surface_pos.y - 1, surface_pos.z),
                    surface,
                    simplex,
                ) {
                    let placed = region.get_block(surface_pos.x, surface_pos.y, surface_pos.z);
                    if blocks::property(placed, "waterlogged") == Some("false") {
                        let new_state = blocks::with_property(placed, "waterlogged", "true");
                        region.set_block_pos(surface_pos, new_state);
                    }
                }
            } else {
                base_place_vegetation(
                    vegetation_feature,
                    registry,
                    region,
                    random,
                    surface_pos,
                    surface,
                    simplex,
                );
            }
        }
    }
    !final_surface.is_empty()
}

fn base_place_vegetation<const N: usize>(
    vegetation_feature: &PlacedFeature,
    registry: &FeatureRegistry,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    vegetation_pos: Pos,
    surface: CaveSurface,
    simplex: &SimplexNoise,
) -> bool {
    place_placed_feature(
        vegetation_feature,
        registry,
        region,
        random,
        vegetation_pos.relative(surface.direction().opposite()),
        None,
        simplex,
    )
}

#[allow(clippy::too_many_arguments)]
fn place_ground_patch<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
    replaceable: &super::config::BlockSet,
    x_radius: i32,
    z_radius: i32,
    ground_state: &super::providers::StateProvider,
    surface: CaveSurface,
    depth: &IntProvider,
    extra_bottom_block_chance: f32,
    vertical_range: i32,
    extra_edge_column_chance: f32,
) -> JavaPosSet {
    let inwards = surface.direction();
    let outwards = inwards.opposite();
    let mut surface_set = JavaPosSet::new();
    for dx in -x_radius..=x_radius {
        let is_x_edge = dx == -x_radius || dx == x_radius;
        for dz in -z_radius..=z_radius {
            let is_z_edge = dz == -z_radius || dz == z_radius;
            let is_edge = is_x_edge || is_z_edge;
            let is_corner = is_x_edge && is_z_edge;
            let is_edge_but_not_corner = is_edge && !is_corner;
            let process = if is_corner {
                false
            } else if !is_edge_but_not_corner {
                true
            } else if extra_edge_column_chance != 0.0 {
                random.next_float().partial_cmp(&extra_edge_column_chance)
                    != Some(core::cmp::Ordering::Greater)
            } else {
                false
            };
            if !process {
                continue;
            }
            let mut pos = Pos::new(origin.x + dx, origin.y, origin.z + dz);
            let mut offset = 0;
            while blocks::is_air(region.get_block(pos.x, pos.y, pos.z)) && offset < vertical_range {
                pos = pos.relative(inwards);
                offset += 1;
            }
            let mut offset2 = 0;
            while !blocks::is_air(region.get_block(pos.x, pos.y, pos.z)) && offset2 < vertical_range
            {
                pos = pos.relative(outwards);
                offset2 += 1;
            }
            let below_pos = pos.relative(surface.direction());
            let below_state = region.get_block(below_pos.x, below_pos.y, below_pos.z);
            if blocks::is_air(region.get_block(pos.x, pos.y, pos.z))
                && blocks::is_face_sturdy(below_state, surface.direction().opposite())
            {
                let mut place_depth = depth.sample(random);
                if extra_bottom_block_chance > 0.0
                    && random.next_float() < extra_bottom_block_chance
                {
                    place_depth += 1;
                }
                let ground_pos = below_pos;
                if place_ground(
                    region,
                    replaceable,
                    random,
                    below_pos,
                    place_depth,
                    ground_state,
                    surface,
                ) {
                    surface_set.insert(ground_pos);
                }
            }
        }
    }
    surface_set
}

fn place_ground<const N: usize>(
    region: &mut FeatureRegion<N>,
    replaceable: &super::config::BlockSet,
    random: &mut dyn RandomSource,
    mut below_pos: Pos,
    depth: i32,
    ground_state: &super::providers::StateProvider,
    surface: CaveSurface,
) -> bool {
    for i in 0..depth {
        let state_to_place = ground_state.get_state(region, random, below_pos);
        let below_state = region.get_block(below_pos.x, below_pos.y, below_pos.z);
        if !same_block(state_to_place, below_state) {
            if !replaceable.contains(below_state) {
                return i != 0;
            }
            region.set_block_pos(below_pos, state_to_place);
            below_pos = below_pos.relative(surface.direction());
        }
    }
    true
}

fn waterlogged_ground_patch<const N: usize>(
    region: &mut FeatureRegion<N>,
    surface: &JavaPosSet,
) -> JavaPosSet {
    let mut water_surface = JavaPosSet::new();
    for surface_pos in surface.iter_vec() {
        if !is_exposed(region, surface_pos) {
            water_surface.insert(surface_pos);
        }
    }
    let water = blocks::default_state("water");
    for surface_pos in water_surface.iter_vec() {
        region.set_block_pos(surface_pos, water);
    }
    water_surface
}

fn is_exposed<const N: usize>(region: &FeatureRegion<N>, pos: Pos) -> bool {
    for direction in [
        Direction::North,
        Direction::East,
        Direction::South,
        Direction::West,
        Direction::Down,
    ] {
        let test_pos = pos.relative(direction);
        let test_state = region.get_block(test_pos.x, test_pos.y, test_pos.z);
        if !blocks::is_face_sturdy(test_state, direction.opposite()) {
            return true;
        }
    }
    false
}

// ---------------------------------------------------------------------------
// Column scanning and speleothems
// ---------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub enum Column {
    Line,
    Range { floor: i32, ceiling: i32 },
    Ray { edge: i32, pointing_up: bool },
}

#[allow(dead_code)]
impl Column {
    pub(crate) fn around(lowest: i32, highest: i32) -> Self {
        Column::Range {
            floor: lowest - 1,
            ceiling: highest + 1,
        }
    }
    pub(crate) fn inside(floor: i32, ceiling: i32) -> Self {
        Column::Range { floor, ceiling }
    }
    fn create(floor: Option<i32>, ceiling: Option<i32>) -> Self {
        match (floor, ceiling) {
            (Some(f), Some(c)) => Column::Range {
                floor: f,
                ceiling: c,
            },
            (Some(f), None) => Column::Ray {
                edge: f,
                pointing_up: true,
            },
            (None, Some(c)) => Column::Ray {
                edge: c,
                pointing_up: false,
            },
            (None, None) => Column::Line,
        }
    }
    fn get_ceiling(self) -> Option<i32> {
        match self {
            Column::Range { ceiling, .. } => Some(ceiling),
            Column::Ray {
                edge,
                pointing_up: false,
            } => Some(edge),
            _ => None,
        }
    }
    fn get_floor(self) -> Option<i32> {
        match self {
            Column::Range { floor, .. } => Some(floor),
            Column::Ray {
                edge,
                pointing_up: true,
            } => Some(edge),
            _ => None,
        }
    }
    fn get_height(self) -> Option<i32> {
        match self {
            Column::Range { floor, ceiling } => Some(ceiling - floor - 1),
            _ => None,
        }
    }
    fn with_floor(self, floor: Option<i32>) -> Self {
        Column::create(floor, self.get_ceiling())
    }
    pub(crate) fn with_ceiling(self, ceiling: Option<i32>) -> Self {
        Column::create(self.get_floor(), ceiling)
    }

    fn scan<FI, FE, const N: usize>(
        region: &FeatureRegion<N>,
        origin: Pos,
        search_range: i32,
        inside_column: &FI,
        valid_edge: &FE,
    ) -> Option<Column>
    where
        FI: Fn(u16) -> bool,
        FE: Fn(u16) -> bool,
    {
        if !inside_column(region.get_block(origin.x, origin.y, origin.z)) {
            return None;
        }
        let nearest_empty_y = origin.y;
        let mut pos = origin;
        // UP
        pos.y = nearest_empty_y;
        let mut i = 1;
        while i < search_range && inside_column(region.get_block(pos.x, pos.y, pos.z)) {
            pos.y += 1;
            i += 1;
        }
        let ceiling = if valid_edge(region.get_block(pos.x, pos.y, pos.z)) {
            Some(pos.y)
        } else {
            None
        };
        // DOWN
        pos.y = nearest_empty_y;
        let mut i = 1;
        while i < search_range && inside_column(region.get_block(pos.x, pos.y, pos.z)) {
            pos.y -= 1;
            i += 1;
        }
        let floor = if valid_edge(region.get_block(pos.x, pos.y, pos.z)) {
            Some(pos.y)
        } else {
            None
        };
        Some(Column::create(floor, ceiling))
    }
}

fn speleothem_is_base(state: u16, base_block: u16, replaceable: &super::config::BlockSet) -> bool {
    same_block(state, base_block) || replaceable.contains(state)
}

fn speleothem_is_empty_or_water(state: u16) -> bool {
    blocks::is_air(state) || blocks::block_name(state) == "water"
}

fn speleothem_is_empty_or_water_or_lava(state: u16) -> bool {
    blocks::is_air(state)
        || blocks::block_name(state) == "water"
        || blocks::block_name(state) == "lava"
}

fn speleothem_is_neither_empty_nor_water(state: u16) -> bool {
    !blocks::is_air(state) && blocks::block_name(state) != "water"
}

fn speleothem_place_base_if_possible<const N: usize>(
    region: &mut FeatureRegion<N>,
    pos: Pos,
    base_block: u16,
    replaceable: &super::config::BlockSet,
) -> bool {
    let state = region.get_block(pos.x, pos.y, pos.z);
    if replaceable.contains(state) {
        region.set_block_pos(pos, default_state_of_block(base_block));
        true
    } else {
        false
    }
}

fn speleothem_create_pointed(direction: Direction, thickness: &str, pointed_block: u16) -> u16 {
    let mut state = default_state_of_block(pointed_block);
    state = blocks::set_property_opt(
        state,
        "vertical_direction",
        match direction {
            Direction::Down => "down",
            Direction::Up => "up",
            _ => "up",
        },
    );
    state = blocks::set_property_opt(state, "thickness", thickness);
    state
}

#[allow(clippy::too_many_arguments)]
fn speleothem_grow<const N: usize>(
    region: &mut FeatureRegion<N>,
    start_pos: Pos,
    tip_direction: Direction,
    height: i32,
    merged_tip: bool,
    base_block: u16,
    pointed_block: u16,
    replaceable: &super::config::BlockSet,
    set_attached: bool,
) {
    let support_pos = start_pos.relative(tip_direction.opposite());
    let support_state = region.get_block(support_pos.x, support_pos.y, support_pos.z);
    if !speleothem_is_base(support_state, base_block, replaceable) {
        return;
    }
    let mut pos = start_pos;
    for remaining in (1..=height).rev() {
        let is_column_base = remaining == height;
        let thickness = if remaining == 2 {
            "frustum"
        } else if remaining == 1 {
            if merged_tip {
                "tip_merge"
            } else {
                "tip"
            }
        } else if is_column_base {
            "base"
        } else {
            "middle"
        };
        let mut state = speleothem_create_pointed(tip_direction, thickness, pointed_block);
        if is_column_base && set_attached {
            state = blocks::set_property_opt(state, "attached", "true");
        }
        if same_block(state, pointed_block) {
            let wl = blocks::fluid_state(region.get_block(pos.x, pos.y, pos.z)).is_water();
            state =
                blocks::set_property_opt(state, "waterlogged", if wl { "true" } else { "false" });
        }
        region.set_block_pos(pos, state);
        pos = pos.relative(tip_direction);
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn place_speleothem<const N: usize>(
    base_block: u16,
    pointed_block: u16,
    replaceable_blocks: &super::config::BlockSet,
    chance_of_taller_generation: f32,
    chance_of_directional_spread: f32,
    chance_of_spread_radius2: f32,
    chance_of_spread_radius3: f32,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    let above = origin.relative(Direction::Up);
    let below = origin.relative(Direction::Down);
    let can_place_above = speleothem_is_base(
        region.get_block(above.x, above.y, above.z),
        base_block,
        replaceable_blocks,
    );
    let can_place_below = speleothem_is_base(
        region.get_block(below.x, below.y, below.z),
        base_block,
        replaceable_blocks,
    );
    let tip_direction = if can_place_above && can_place_below {
        if random.next_bool() {
            Direction::Down
        } else {
            Direction::Up
        }
    } else if can_place_above {
        Direction::Down
    } else if can_place_below {
        Direction::Up
    } else {
        return false;
    };
    let root_pos = origin.relative(tip_direction.opposite());
    speleothem_place_base_if_possible(region, root_pos, base_block, replaceable_blocks);
    for direction in Direction::HORIZONTAL {
        if random.next_float() <= chance_of_directional_spread {
            let pos1 = root_pos.relative(direction);
            speleothem_place_base_if_possible(region, pos1, base_block, replaceable_blocks);
            if random.next_float() <= chance_of_spread_radius2 {
                let pos2 = pos1.relative(Direction::random(random));
                speleothem_place_base_if_possible(region, pos2, base_block, replaceable_blocks);
                if random.next_float() <= chance_of_spread_radius3 {
                    let pos3 = pos2.relative(Direction::random(random));
                    speleothem_place_base_if_possible(region, pos3, base_block, replaceable_blocks);
                }
            }
        }
    }
    let beyond = origin.relative(tip_direction);
    let height = if random.next_float() < chance_of_taller_generation
        && speleothem_is_empty_or_water(region.get_block(beyond.x, beyond.y, beyond.z))
    {
        2
    } else {
        1
    };
    speleothem_grow(
        region,
        origin,
        tip_direction,
        height,
        false,
        base_block,
        pointed_block,
        replaceable_blocks,
        false,
    );
    true
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn place_speleothem_cluster<const N: usize>(
    base_block: u16,
    pointed_block: u16,
    replaceable_blocks: &super::config::BlockSet,
    floor_to_ceiling_search_range: i32,
    height_provider: &IntProvider,
    radius_provider: &IntProvider,
    max_stalagmite_stalactite_height_diff: i32,
    height_deviation: i32,
    layer_thickness: &IntProvider,
    density: &FloatProvider,
    wetness: &FloatProvider,
    chance_at_max_distance: f32,
    max_distance_from_edge: i32,
    max_distance_from_center_bias: i32,
    placement_mode: SpeleothemPlacementMode,
    set_attached_base: bool,
    allow_water_placement: bool,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    if !speleothem_is_empty_or_water(region.get_block(origin.x, origin.y, origin.z)) {
        return false;
    }
    let height = height_provider.sample(random);
    let wet = wetness.sample(random);
    let dens = density.sample(random);
    let x_radius = radius_provider.sample(random);
    let z_radius = radius_provider.sample(random);
    for dx in -x_radius..=x_radius {
        for dz in -z_radius..=z_radius {
            let x_edge = x_radius - dx.abs();
            let z_edge = z_radius - dz.abs();
            let distance_from_edge = x_edge.min(z_edge);
            let chance = clamped_map_f32(
                distance_from_edge as f32,
                0.0,
                max_distance_from_edge as f32,
                chance_at_max_distance,
                1.0,
            ) as f64;
            let pos = Pos::new(origin.x + dx, origin.y, origin.z + dz);
            speleothem_cluster_place_column(
                region,
                random,
                pos,
                dx,
                dz,
                wet,
                chance,
                height,
                dens,
                base_block,
                pointed_block,
                replaceable_blocks,
                floor_to_ceiling_search_range,
                max_stalagmite_stalactite_height_diff,
                height_deviation,
                layer_thickness,
                max_distance_from_center_bias,
                placement_mode,
                set_attached_base,
                allow_water_placement,
            );
        }
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn speleothem_cluster_place_column<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    pos: Pos,
    dx: i32,
    dz: i32,
    chance_of_water: f32,
    chance_of_speleothem: f64,
    cluster_height: i32,
    density: f32,
    base_block: u16,
    pointed_block: u16,
    replaceable_blocks: &super::config::BlockSet,
    search_range: i32,
    max_diff: i32,
    height_deviation: i32,
    layer_thickness: &IntProvider,
    max_distance_from_center_bias: i32,
    placement_mode: SpeleothemPlacementMode,
    set_attached_base: bool,
    allow_water_placement: bool,
) {
    let can_place = |state: u16| {
        if allow_water_placement {
            speleothem_is_empty_or_water(state)
        } else {
            blocks::is_air(state)
        }
    };
    let base_column = match Column::scan(
        region,
        pos,
        search_range,
        &can_place,
        &speleothem_is_neither_empty_nor_water,
    ) {
        Some(c) => c,
        None => return,
    };
    let placement_column = {
        let floor = if placement_mode != SpeleothemPlacementMode::CeilingOnly {
            base_column.get_floor()
        } else {
            None
        };
        let ceiling = if placement_mode != SpeleothemPlacementMode::FloorOnly {
            base_column.get_ceiling()
        } else {
            None
        };
        Column::create(floor, ceiling)
    };
    let ceiling = placement_column.get_ceiling();
    let base_floor = placement_column.get_floor();
    if ceiling.is_none() && base_floor.is_none() {
        return;
    }
    let want_pool = random.next_float() < chance_of_water;
    let column = if want_pool {
        if let Some(fy) = base_floor {
            if speleothem_can_place_pool(
                region,
                Pos::new(pos.x, fy, pos.z),
                base_block,
                pointed_block,
            ) {
                let col = placement_column.with_floor(Some(fy - 1));
                region.set_block_pos(Pos::new(pos.x, fy, pos.z), blocks::default_state("water"));
                col
            } else {
                placement_column
            }
        } else {
            placement_column
        }
    } else {
        placement_column
    };
    let floor = column.get_floor();
    let want_stalactite = random.next_double() < chance_of_speleothem;
    let mut stalactite_height = 0;
    if let Some(cy) = ceiling {
        if want_stalactite && !(blocks::block_name(region.get_block(pos.x, cy, pos.z)) == "lava") {
            let thickness = layer_thickness.sample(random);
            speleothem_replace_with_base(
                region,
                Pos::new(pos.x, cy, pos.z),
                thickness,
                Direction::Up,
                base_block,
                replaceable_blocks,
            );
            let mut max_height = if placement_mode != SpeleothemPlacementMode::FloorAndCeiling {
                match base_column.get_height() {
                    Some(h) => cluster_height.min(h),
                    None => cluster_height,
                }
            } else {
                cluster_height
            };
            if placement_mode == SpeleothemPlacementMode::FloorAndCeiling {
                if let Some(fy) = floor {
                    max_height = cluster_height.min(cy - fy);
                }
            }
            stalactite_height = speleothem_cluster_height(
                random,
                dx,
                dz,
                density,
                max_height,
                max_distance_from_center_bias,
                height_deviation,
            );
        }
    }
    let want_stalagmite = random.next_double() < chance_of_speleothem;
    let mut stalagmite_height = 0;
    if let Some(fy) = floor {
        if want_stalagmite && !(blocks::block_name(region.get_block(pos.x, fy, pos.z)) == "lava") {
            let thickness = layer_thickness.sample(random);
            speleothem_replace_with_base(
                region,
                Pos::new(pos.x, fy, pos.z),
                thickness,
                Direction::Down,
                base_block,
                replaceable_blocks,
            );
            if ceiling.is_some() {
                let diff = random.next_int_bound(max_diff * 2 + 1) - max_diff;
                stalagmite_height = (stalactite_height + diff).max(0);
            } else {
                let max_height = if placement_mode != SpeleothemPlacementMode::FloorAndCeiling {
                    match base_column.get_height() {
                        Some(h) => cluster_height.min(h),
                        None => cluster_height,
                    }
                } else {
                    cluster_height
                };
                stalagmite_height = speleothem_cluster_height(
                    random,
                    dx,
                    dz,
                    density,
                    max_height,
                    max_distance_from_center_bias,
                    height_deviation,
                );
            }
        }
    }
    let (mut actual_stalactite, mut actual_stalagmite) =
        if let (Some(cy), Some(fy)) = (ceiling, floor) {
            if cy - stalactite_height <= fy + stalagmite_height {
                let lowest_bottom = (cy - stalactite_height).max(fy + 1);
                let highest_top = (fy + stalagmite_height).min(cy - 1);
                let bottom = random_between_inclusive(random, lowest_bottom, highest_top + 1);
                let top = bottom - 1;
                (cy - bottom, top - fy)
            } else {
                (stalactite_height, stalagmite_height)
            }
        } else {
            (stalactite_height, stalagmite_height)
        };
    if let Some(cy) = ceiling {
        actual_stalactite = speleothem_cluster_available_height(
            region,
            Pos::new(pos.x, cy - 1, pos.z),
            Direction::Down,
            actual_stalactite,
            &can_place,
        );
    }
    if let Some(fy) = floor {
        actual_stalagmite = speleothem_cluster_available_height(
            region,
            Pos::new(pos.x, fy + 1, pos.z),
            Direction::Up,
            actual_stalagmite,
            &can_place,
        );
    }
    let merge_tips = random.next_bool()
        && actual_stalactite > 0
        && actual_stalagmite > 0
        && column.get_height().is_some()
        && actual_stalactite + actual_stalagmite == column.get_height().unwrap();
    if let Some(cy) = ceiling {
        speleothem_grow(
            region,
            Pos::new(pos.x, cy - 1, pos.z),
            Direction::Down,
            actual_stalactite,
            merge_tips,
            base_block,
            pointed_block,
            replaceable_blocks,
            set_attached_base,
        );
    }
    if let Some(fy) = floor {
        speleothem_grow(
            region,
            Pos::new(pos.x, fy + 1, pos.z),
            Direction::Up,
            actual_stalagmite,
            merge_tips,
            base_block,
            pointed_block,
            replaceable_blocks,
            set_attached_base,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn speleothem_cluster_height(
    random: &mut dyn RandomSource,
    dx: i32,
    dz: i32,
    density: f32,
    max_height: i32,
    max_distance_from_center_bias: i32,
    height_deviation: i32,
) -> i32 {
    if random.next_float() > density {
        return 0;
    }
    let distance_from_center = dx.abs() + dz.abs();
    let height_mean = clamped_map_f64(
        distance_from_center as f64,
        0.0,
        max_distance_from_center_bias as f64,
        max_height as f64 / 2.0,
        0.0,
    ) as f32;
    let n = height_mean + (random.next_gaussian() as f32) * height_deviation as f32;
    let clamped = clamp_f32(n, 0.0, max_height as f32);
    clamped as i32
}

fn speleothem_cluster_available_height<F, const N: usize>(
    region: &FeatureRegion<N>,
    base_pos: Pos,
    direction: Direction,
    desired_height: i32,
    can_place: &F,
) -> i32
where
    F: Fn(u16) -> bool,
{
    let mut pos = base_pos;
    let mut available = 0;
    while available < desired_height && can_place(region.get_block(pos.x, pos.y, pos.z)) {
        available += 1;
        pos = pos.relative(direction);
    }
    available
}

fn speleothem_can_place_pool<const N: usize>(
    region: &FeatureRegion<N>,
    pos: Pos,
    base_block: u16,
    pointed_block: u16,
) -> bool {
    let state = region.get_block(pos.x, pos.y, pos.z);
    if blocks::block_name(state) == "water"
        || same_block(state, base_block)
        || same_block(state, pointed_block)
    {
        return false;
    }
    let above_state = region.get_block(pos.x, pos.y + 1, pos.z);
    if blocks::fluid_state(above_state).is_water() {
        return false;
    }
    for direction in Direction::HORIZONTAL {
        let n = pos.relative(direction);
        if !speleothem_can_be_adjacent_to_water(region, n) {
            return false;
        }
    }
    speleothem_can_be_adjacent_to_water(region, pos.below())
}

fn speleothem_can_be_adjacent_to_water<const N: usize>(
    region: &FeatureRegion<N>,
    pos: Pos,
) -> bool {
    let state = region.get_block(pos.x, pos.y, pos.z);
    blocks::is_in_tag(state, "base_stone_overworld") || blocks::fluid_state(state).is_water()
}

#[allow(clippy::too_many_arguments)]
fn speleothem_replace_with_base<const N: usize>(
    region: &mut FeatureRegion<N>,
    first_pos: Pos,
    max_count: i32,
    direction: Direction,
    base_block: u16,
    replaceable_blocks: &super::config::BlockSet,
) {
    let mut pos = first_pos;
    for _ in 0..max_count {
        if !speleothem_place_base_if_possible(region, pos, base_block, replaceable_blocks) {
            return;
        }
        pos = pos.relative(direction);
    }
}

// ---------------------------------------------------------------------------
// Large speleothem
// ---------------------------------------------------------------------------

fn speleothem_utils_get_height(xz_distance: f64, radius: f64, scale: f64, bluntness: f64) -> f64 {
    let xz_distance = if xz_distance < bluntness {
        bluntness
    } else {
        xz_distance
    };
    let r = xz_distance / radius * 0.384;
    let part1 = 0.75 * libm::pow(r, 1.3333333333333333);
    let part2 = libm::pow(r, 0.6666666666666666);
    let part3 = 0.3333333333333333 * libm::log(r);
    let mut height = scale * (part1 - part2 - part3);
    if height < 0.0 {
        height = 0.0;
    }
    height / 0.384 * radius
}

fn speleothem_utils_circle_embedded<const N: usize>(
    region: &FeatureRegion<N>,
    center: Pos,
    xz_radius: i32,
) -> bool {
    if speleothem_is_empty_or_water_or_lava(region.get_block(center.x, center.y, center.z)) {
        return false;
    }
    let mut angle = 0.0f32;
    let increment = 6.0f32 / xz_radius as f32;
    while angle < (core::f32::consts::PI * 2.0) {
        // Find angle loop condition in Java uses float angle < (float)(Math.PI * 2)
        let dx = (mth_cos_f32(angle) * xz_radius as f32) as i32;
        let dz = (mth_sin_f32(angle) * xz_radius as f32) as i32;
        let p = Pos::new(center.x + dx, center.y, center.z + dz);
        if speleothem_is_empty_or_water_or_lava(region.get_block(p.x, p.y, p.z)) {
            return false;
        }
        angle += increment;
    }
    true
}

struct WindOffsetter {
    origin_y: i32,
    wind_speed: Option<(f64, f64)>,
    max_offset: i32,
}

impl WindOffsetter {
    fn none() -> Self {
        Self {
            origin_y: 0,
            wind_speed: None,
            max_offset: 0,
        }
    }
    fn new(
        origin_y: i32,
        random: &mut dyn RandomSource,
        wind_speed: &FloatProvider,
        max_offset: i32,
    ) -> Self {
        let speed = wind_speed.sample(random);
        let direction = random.next_float() * (core::f32::consts::PI);
        let wx = (mth_cos(direction as f64) * speed) as f64;
        let wz = (mth_sin(direction as f64) * speed) as f64;
        Self {
            origin_y,
            wind_speed: Some((wx, wz)),
            max_offset,
        }
    }
    fn offset(&self, pos: Pos) -> Pos {
        match self.wind_speed {
            None => pos,
            Some((wx, wz)) => {
                let dy = (self.origin_y - pos.y) as f64;
                let dx = clamp_i32(
                    libm::floor(wx * dy) as i32,
                    -self.max_offset,
                    self.max_offset,
                );
                let dz = clamp_i32(
                    libm::floor(wz * dy) as i32,
                    -self.max_offset,
                    self.max_offset,
                );
                Pos::new(pos.x + dx, pos.y, pos.z + dz)
            }
        }
    }
}

struct LargeSpeleothem {
    base_block: u16,
    root: Pos,
    pointing_up: bool,
    radius: i32,
    bluntness: f64,
    scale: f64,
}

impl LargeSpeleothem {
    fn new(
        base_block: u16,
        root: Pos,
        pointing_up: bool,
        radius: i32,
        bluntness: f64,
        scale: f64,
    ) -> Self {
        Self {
            base_block,
            root,
            pointing_up,
            radius,
            bluntness,
            scale,
        }
    }
    fn get_height_at_radius(&self, check_radius: f32) -> i32 {
        speleothem_utils_get_height(
            check_radius as f64,
            self.radius as f64,
            self.scale,
            self.bluntness,
        ) as i32
    }
    fn get_height(&self) -> i32 {
        self.get_height_at_radius(0.0)
    }
    fn move_back_until_embedded<const N: usize>(
        &mut self,
        region: &FeatureRegion<N>,
        wind: &WindOffsetter,
    ) -> bool {
        while self.radius > 1 {
            let mut new_root = self.root;
            let max_tries = 10.min(self.get_height());
            for _ in 0..max_tries {
                if blocks::block_name(region.get_block(new_root.x, new_root.y, new_root.z))
                    == "lava"
                {
                    return false;
                }
                if speleothem_utils_circle_embedded(region, wind.offset(new_root), self.radius) {
                    self.root = new_root;
                    return true;
                }
                new_root.y += if self.pointing_up { -1 } else { 1 };
            }
            self.radius /= 2;
        }
        false
    }
    fn place_blocks<const N: usize>(
        &self,
        region: &mut FeatureRegion<N>,
        random: &mut dyn RandomSource,
        wind: &WindOffsetter,
    ) {
        for dx in -self.radius..=self.radius {
            for dz in -self.radius..=self.radius {
                let current_radius = sqrt_f32((dx * dx + dz * dz) as f32);
                if current_radius > self.radius as f32 {
                    continue;
                }
                let mut height = self.get_height_at_radius(current_radius);
                if height > 0 {
                    if random.next_float() < 0.2 {
                        let factor = random_between_f32(random.next_float(), 0.8, 1.0);
                        height = (height as f32 * factor) as i32;
                    }
                    let mut pos = Pos::new(self.root.x + dx, self.root.y, self.root.z + dz);
                    let mut has_been_out_of_stone = false;
                    let max_y = if self.pointing_up {
                        region.get_height(HeightmapType::WorldSurfaceWg, pos.x, pos.z)
                    } else {
                        i32::MAX
                    };
                    for _ in 0..height {
                        if pos.y >= max_y {
                            break;
                        }
                        let wind_pos = wind.offset(pos);
                        let state = region.get_block(wind_pos.x, wind_pos.y, wind_pos.z);
                        if speleothem_is_empty_or_water_or_lava(state) {
                            has_been_out_of_stone = true;
                            region.set_block_pos(wind_pos, default_state_of_block(self.base_block));
                        } else if has_been_out_of_stone
                            && blocks::is_in_tag(state, "base_stone_overworld")
                        {
                            break;
                        }
                        pos.y += if self.pointing_up { 1 } else { -1 };
                    }
                }
            }
        }
    }
    fn is_suitable_for_wind(&self, min_radius: i32, min_bluntness: f32) -> bool {
        self.radius >= min_radius && self.bluntness >= min_bluntness as f64
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn place_large_speleothem<const N: usize>(
    base_block: u16,
    replaceable_blocks: &super::config::BlockSet,
    floor_to_ceiling_search_range: i32,
    column_radius: &IntProvider,
    height_scale: &FloatProvider,
    max_ratio: f32,
    stalactite_bluntness: &FloatProvider,
    stalagmite_bluntness: &FloatProvider,
    wind_speed: &FloatProvider,
    min_radius_for_wind: i32,
    min_bluntness_for_wind: f32,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    if !speleothem_is_empty_or_water(region.get_block(origin.x, origin.y, origin.z)) {
        return false;
    }
    let inside = |state: u16| speleothem_is_empty_or_water(state);
    let valid_edge = |state: u16| {
        speleothem_is_base(state, base_block, replaceable_blocks)
            || blocks::block_name(state) == "lava"
    };
    let column = match Column::scan(
        region,
        origin,
        floor_to_ceiling_search_range,
        &inside,
        &valid_edge,
    ) {
        Some(c) => c,
        None => return false,
    };
    let range = match column {
        Column::Range { floor, ceiling } => (floor, ceiling),
        _ => return false,
    };
    let (floor, ceiling) = range;
    let height = ceiling - floor - 1;
    if height < 4 {
        return false;
    }
    let max_radius_based = (height as f32 * max_ratio) as i32;
    let max_radius = clamp_i32(
        max_radius_based,
        column_radius.min_inclusive(),
        column_radius.max_inclusive(),
    );
    let radius = random_between_inclusive(random, column_radius.min_inclusive(), max_radius);
    let mut stalactite = LargeSpeleothem::new(
        base_block,
        Pos::new(origin.x, ceiling - 1, origin.z),
        false,
        radius,
        stalactite_bluntness.sample(random) as f64,
        height_scale.sample(random) as f64,
    );
    let mut stalagmite = LargeSpeleothem::new(
        base_block,
        Pos::new(origin.x, floor + 1, origin.z),
        true,
        radius,
        stalagmite_bluntness.sample(random) as f64,
        height_scale.sample(random) as f64,
    );
    let wind = if stalactite.is_suitable_for_wind(min_radius_for_wind, min_bluntness_for_wind)
        && stalagmite.is_suitable_for_wind(min_radius_for_wind, min_bluntness_for_wind)
    {
        WindOffsetter::new(origin.y, random, wind_speed, 16 - radius)
    } else {
        WindOffsetter::none()
    };
    let stalactite_ok = stalactite.move_back_until_embedded(region, &wind);
    let stalagmite_ok = stalagmite.move_back_until_embedded(region, &wind);
    if stalactite_ok {
        stalactite.place_blocks(region, random, &wind);
    }
    if stalagmite_ok {
        stalagmite.place_blocks(region, random, &wind);
    }
    true
}

// ---------------------------------------------------------------------------
// Iceberg
// ---------------------------------------------------------------------------

pub(crate) fn place_iceberg<const N: usize>(
    main_state: u16,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    let origin = Pos::new(origin.x, crate::generator::OVERWORLD_SEA_LEVEL, origin.z);
    let snow_on_top = random.next_double() > 0.7;
    let shape_angle = random.next_double() * 2.0 * core::f64::consts::PI;
    let shape_ellipse_a = 11 - random.next_int_bound(5);
    let shape_ellipse_c = 3 + random.next_int_bound(3);
    let is_ellipse = random.next_double() > 0.7;
    let mut over_water_height = if is_ellipse {
        random.next_int_bound(6) + 6
    } else {
        random.next_int_bound(15) + 3
    };
    if !is_ellipse && random.next_double() > 0.9 {
        over_water_height += random.next_int_bound(19) + 7;
    }
    let under_water_height = (over_water_height + random.next_int_bound(11)).min(18);
    let width = (over_water_height + random.next_int_bound(7) - random.next_int_bound(5)).min(11);
    let a = if is_ellipse { shape_ellipse_a } else { 11 };

    for xo in -a..a {
        for zo in -a..a {
            for y_off in 0..over_water_height {
                let radius = if is_ellipse {
                    iceberg_height_dependent_radius_ellipse(y_off, over_water_height, width)
                } else {
                    iceberg_height_dependent_radius_round(random, y_off, over_water_height, width)
                };
                if is_ellipse || xo < radius {
                    iceberg_generate_block(
                        region,
                        random,
                        origin,
                        over_water_height,
                        xo,
                        y_off,
                        zo,
                        radius,
                        a,
                        is_ellipse,
                        shape_ellipse_c,
                        shape_angle,
                        snow_on_top,
                        main_state,
                    );
                }
            }
        }
    }
    iceberg_smooth(
        region,
        origin,
        width,
        over_water_height,
        is_ellipse,
        shape_ellipse_a,
    );
    for xo in -a..a {
        for zo in -a..a {
            let mut y_off = -1;
            while y_off > -under_water_height {
                let new_a = if is_ellipse {
                    libm::ceilf(
                        a as f32
                            * (1.0f32
                                - libm::pow(y_off as f64, 2.0) as f32
                                    / (under_water_height as f32 * 8.0f32)),
                    ) as i32
                } else {
                    a
                };
                let radius = iceberg_height_dependent_radius_steep(
                    random,
                    -y_off,
                    under_water_height,
                    width,
                );
                if xo < radius {
                    iceberg_generate_block(
                        region,
                        random,
                        origin,
                        under_water_height,
                        xo,
                        y_off,
                        zo,
                        radius,
                        new_a,
                        is_ellipse,
                        shape_ellipse_c,
                        shape_angle,
                        snow_on_top,
                        main_state,
                    );
                }
                y_off -= 1;
            }
        }
    }
    let do_cut_out = if is_ellipse {
        random.next_double() > 0.1
    } else {
        random.next_double() > 0.7
    };
    if do_cut_out {
        iceberg_generate_cut_out(
            random,
            region,
            width,
            over_water_height,
            origin,
            is_ellipse,
            shape_ellipse_a,
            shape_angle,
            shape_ellipse_c,
        );
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn iceberg_generate_cut_out<const N: usize>(
    random: &mut dyn RandomSource,
    region: &mut FeatureRegion<N>,
    width: i32,
    height: i32,
    global_origin: Pos,
    is_ellipse: bool,
    shape_ellipse_a: i32,
    shape_angle: f64,
    shape_ellipse_c: i32,
) {
    let random_sign_x = if random.next_bool() { -1 } else { 1 };
    let random_sign_z = if random.next_bool() { -1 } else { 1 };
    let bound_x = (width / 2 - 2).max(1);
    let mut x_off = random.next_int_bound(bound_x);
    if random.next_bool() {
        x_off = width / 2 + 1 - random.next_int_bound((width - width / 2 - 1).max(1));
    }
    let bound_z = (width / 2 - 2).max(1);
    let mut z_off = random.next_int_bound(bound_z);
    if random.next_bool() {
        z_off = width / 2 + 1 - random.next_int_bound((width - width / 2 - 1).max(1));
    }
    if is_ellipse {
        let v = random.next_int_bound((shape_ellipse_a - 5).max(1));
        x_off = v;
        z_off = v;
    }
    let local_origin = Pos::new(random_sign_x * x_off, 0, random_sign_z * z_off);
    let angle = if is_ellipse {
        shape_angle + core::f64::consts::FRAC_PI_2
    } else {
        random.next_double() * 2.0 * core::f64::consts::PI
    };
    let mut y_off = 0;
    while y_off < height - 3 {
        let radius = iceberg_height_dependent_radius_round(random, y_off, height, width);
        iceberg_carve(
            radius,
            y_off,
            global_origin,
            region,
            false,
            angle,
            local_origin,
            shape_ellipse_a,
            shape_ellipse_c,
        );
        y_off += 1;
    }
    let mut y_off = -1;
    while y_off > -height + random.next_int_bound(5) {
        let radius = iceberg_height_dependent_radius_steep(random, -y_off, height, width);
        iceberg_carve(
            radius,
            y_off,
            global_origin,
            region,
            true,
            angle,
            local_origin,
            shape_ellipse_a,
            shape_ellipse_c,
        );
        y_off -= 1;
    }
}

#[allow(clippy::too_many_arguments)]
fn iceberg_carve<const N: usize>(
    radius: i32,
    y_off: i32,
    global_origin: Pos,
    region: &mut FeatureRegion<N>,
    under_water: bool,
    angle: f64,
    local_origin: Pos,
    shape_ellipse_a: i32,
    shape_ellipse_c: i32,
) {
    let a = radius + 1 + shape_ellipse_a / 3;
    let c = (radius - 3).min(3) + shape_ellipse_c / 2 - 1;
    for xo in -a..a {
        for zo in -a..a {
            let signed_dist = iceberg_signed_distance_ellipse(xo, zo, local_origin, a, c, angle);
            if signed_dist < 0.0 {
                let pos = Pos::new(
                    global_origin.x + xo,
                    global_origin.y + y_off,
                    global_origin.z + zo,
                );
                let state = region.get_block(pos.x, pos.y, pos.z);
                if iceberg_is_state(state) || blocks::block_name(state) == "snow_block" {
                    if under_water {
                        region.set_block_pos(pos, blocks::default_state("water"));
                    } else {
                        region.set_block_pos(pos, blocks::default_state("air"));
                        let above = Pos::new(pos.x, pos.y + 1, pos.z);
                        if blocks::block_name(region.get_block(above.x, above.y, above.z)) == "snow"
                        {
                            region.set_block_pos(above, blocks::default_state("air"));
                        }
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn iceberg_generate_block<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
    height: i32,
    xo: i32,
    y_off: i32,
    zo: i32,
    radius: i32,
    a: i32,
    is_ellipse: bool,
    shape_ellipse_c: i32,
    shape_angle: f64,
    snow_on_top: bool,
    main_block_state: u16,
) {
    let signed_dist = if is_ellipse {
        let c = iceberg_get_ellipse_c(y_off, height, shape_ellipse_c);
        iceberg_signed_distance_ellipse(xo, zo, Pos::new(0, 0, 0), a, c, shape_angle)
    } else {
        iceberg_signed_distance_circle(xo, zo, Pos::new(0, 0, 0), radius, random)
    };
    if signed_dist < 0.0 {
        let pos = Pos::new(origin.x + xo, origin.y + y_off, origin.z + zo);
        let compare_val = if is_ellipse {
            -0.5
        } else {
            -6.0 - random.next_int_bound(3) as f64
        };
        if signed_dist > compare_val && random.next_double() > 0.9 {
            return;
        }
        iceberg_set_block(
            pos,
            region,
            random,
            height - y_off,
            height,
            is_ellipse,
            snow_on_top,
            main_block_state,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn iceberg_set_block<const N: usize>(
    pos: Pos,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    h_diff: i32,
    height: i32,
    is_ellipse: bool,
    snow_on_top: bool,
    main_block_state: u16,
) {
    let state = region.get_block(pos.x, pos.y, pos.z);
    let state_name = blocks::block_name(state);
    if blocks::is_air(state)
        || state_name == "snow_block"
        || state_name == "ice"
        || state_name == "water"
    {
        let randomness = if !is_ellipse {
            true
        } else {
            random.next_double() > 0.05
        };
        let divisor = if is_ellipse { 3 } else { 2 };
        if snow_on_top
            && state_name != "water"
            && (h_diff as f64)
                <= random.next_int_bound((height / divisor).max(1)) as f64 + height as f64 * 0.6
            && randomness
        {
            region.set_block_pos(pos, blocks::default_state("snow_block"));
        } else {
            region.set_block_pos(pos, main_block_state);
        }
    }
}

fn iceberg_get_ellipse_c(y_off: i32, height: i32, shape_ellipse_c: i32) -> i32 {
    if y_off > 0 && height - y_off <= 3 {
        shape_ellipse_c - (4 - (height - y_off))
    } else {
        shape_ellipse_c
    }
}

fn iceberg_signed_distance_circle(
    xo: i32,
    zo: i32,
    origin: Pos,
    radius: i32,
    random: &mut dyn RandomSource,
) -> f64 {
    let off = 10.0f32 * clamp_f32(random.next_float(), 0.2, 0.8) / radius as f32;
    off as f64 + libm::pow((xo - origin.x) as f64, 2.0) + libm::pow((zo - origin.z) as f64, 2.0)
        - libm::pow(radius as f64, 2.0)
}

fn iceberg_signed_distance_ellipse(
    xo: i32,
    zo: i32,
    origin: Pos,
    a: i32,
    c: i32,
    angle: f64,
) -> f64 {
    let dx = (xo - origin.x) as f64;
    let dz = (zo - origin.z) as f64;
    libm::pow(
        (dx * libm::cos(angle) - dz * libm::sin(angle)) / a as f64,
        2.0,
    ) + libm::pow(
        (dx * libm::sin(angle) + dz * libm::cos(angle)) / c as f64,
        2.0,
    ) - 1.0
}

fn iceberg_height_dependent_radius_round(
    random: &mut dyn RandomSource,
    y_off: i32,
    height: i32,
    width: i32,
) -> i32 {
    let k = 3.5f32 - random.next_float();
    let mut scale =
        (1.0f32 - libm::pow(y_off as f64, 2.0) as f32 / (height as f32 * k)) * width as f32;
    if height > 15 + random.next_int_bound(5) {
        let threshold = 3 + random.next_int_bound(6);
        let temp_y_off = if y_off < threshold { y_off / 2 } else { y_off };
        scale = (1.0f32 - temp_y_off as f32 / (height as f32 * k * 0.4f32)) * width as f32;
    }
    libm::ceilf(scale / 2.0f32) as i32
}

fn iceberg_height_dependent_radius_ellipse(y_off: i32, height: i32, width: i32) -> i32 {
    let k = 1.0f32;
    let scale = (1.0f32 - libm::pow(y_off as f64, 2.0) as f32 / (height as f32 * k)) * width as f32;
    libm::ceilf(scale / 2.0f32) as i32
}

fn iceberg_height_dependent_radius_steep(
    random: &mut dyn RandomSource,
    y_off: i32,
    height: i32,
    width: i32,
) -> i32 {
    let k = 1.0f32 + random.next_float() / 2.0f32;
    let scale = (1.0f32 - y_off as f32 / (height as f32 * k)) * width as f32;
    libm::ceilf(scale / 2.0f32) as i32
}

fn iceberg_is_state(state: u16) -> bool {
    let name = blocks::block_name(state);
    name == "packed_ice" || name == "snow_block" || name == "blue_ice"
}

fn iceberg_smooth<const N: usize>(
    region: &mut FeatureRegion<N>,
    origin: Pos,
    width: i32,
    height: i32,
    is_ellipse: bool,
    shape_ellipse_a: i32,
) {
    let a = if is_ellipse {
        shape_ellipse_a
    } else {
        width / 2
    };
    for x in -a..=a {
        for z in -a..=a {
            for y_off in 0..=height {
                let pos = Pos::new(origin.x + x, origin.y + y_off, origin.z + z);
                let state = region.get_block(pos.x, pos.y, pos.z);
                if iceberg_is_state(state) || blocks::block_name(state) == "snow" {
                    let below_pos = pos.below();
                    if blocks::is_air(region.get_block(below_pos.x, below_pos.y, below_pos.z)) {
                        region.set_block_pos(pos, blocks::default_state("air"));
                        let above = pos.above();
                        region.set_block_pos(above, blocks::default_state("air"));
                    } else if iceberg_is_state(state) {
                        let sides = [pos.west(), pos.east(), pos.north(), pos.south()];
                        let mut counter = 0;
                        for side in sides {
                            if !iceberg_is_state(region.get_block(side.x, side.y, side.z)) {
                                counter += 1;
                            }
                        }
                        if counter >= 3 {
                            region.set_block_pos(pos, blocks::default_state("air"));
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Crevasse
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct CrevasseColumn {
    surface_pos: Pos,
    original_surface_block: u16,
    depth: i32,
}

impl CrevasseColumn {
    fn bottom_y(&self) -> i32 {
        self.surface_pos.y - self.depth
    }
    fn contains_y(&self, y: i32) -> bool {
        y >= self.bottom_y() && y <= self.surface_pos.y
    }
}

#[derive(Clone, Copy)]
struct CrevasseSurface {
    pos: Pos,
    block: u16,
}

fn crevasse_would_expose_side_liquid<const N: usize>(region: &FeatureRegion<N>, pos: Pos) -> bool {
    for dir in Direction::HORIZONTAL {
        let p = pos.relative(dir);
        if !region.get_fluid(p.x, p.y, p.z).is_empty() {
            return true;
        }
    }
    false
}

fn crevasse_find_carvable_surface<const N: usize>(
    region: &FeatureRegion<N>,
    center_pos: Pos,
    search_range: i32,
    carvable: &BlockPredicate,
) -> Option<CrevasseSurface> {
    let mut pos = Pos::new(center_pos.x, center_pos.y + search_range / 2, center_pos.z);
    let mut is_block_above_empty = blocks::is_air(region.get_block(pos.x, pos.y + 1, pos.z));
    let min_y = region.min_y.max(pos.y - search_range);
    while pos.y >= min_y {
        let block = region.get_block(pos.x, pos.y, pos.z);
        if carvable.test(region, pos) && is_block_above_empty {
            return Some(CrevasseSurface { pos, block });
        }
        is_block_above_empty = blocks::is_air(block);
        pos.y -= 1;
    }
    None
}

fn crevasse_get_fill_level(
    columns: &alloc::collections::BTreeMap<(i32, i32), CrevasseColumn>,
    origin_surface_y: i32,
    fill_depth: i32,
) -> i32 {
    let lowest = columns
        .values()
        .min_by_key(|c| c.surface_pos.y)
        .unwrap()
        .surface_pos
        .y;
    (origin_surface_y - fill_depth).min(lowest - 1)
}

fn crevasse_has_steep_neighbor(
    columns: &alloc::collections::BTreeMap<(i32, i32), CrevasseColumn>,
    column: &CrevasseColumn,
) -> bool {
    for facing in Direction::HORIZONTAL {
        let np = column.surface_pos.relative(facing);
        if let Some(neighbor) = columns.get(&(np.x, np.z)) {
            if (column.surface_pos.y - neighbor.surface_pos.y).abs() > 1 {
                return true;
            }
        }
    }
    false
}

fn crevasse_remove_disconnected_columns(
    columns: &mut alloc::collections::BTreeMap<(i32, i32), CrevasseColumn>,
    origin_surface_pos: Pos,
) {
    let origin_column = match columns.get(&(origin_surface_pos.x, origin_surface_pos.z)) {
        Some(c) => c.clone(),
        None => {
            columns.clear();
            return;
        }
    };
    if !crevasse_has_steep_neighbor(columns, &origin_column) {
        let mut connected = Vec::new();
        let mut processed = alloc::collections::BTreeSet::new();
        connected.push(origin_column);
        processed.insert((origin_surface_pos.x, origin_surface_pos.z));
        let mut index = 0usize;
        while index < connected.len() {
            let column = connected[index].clone();
            for facing in Direction::HORIZONTAL {
                let np = column.surface_pos.relative(facing);
                if let Some(neighbor) = columns.get(&(np.x, np.z)) {
                    let neighbor_index = (np.x, np.z);
                    if !processed.contains(&neighbor_index)
                        && !crevasse_has_steep_neighbor(columns, neighbor)
                    {
                        connected.push(neighbor.clone());
                        processed.insert(neighbor_index);
                    }
                }
            }
            index += 1;
        }
        columns.clear();
        for column in connected {
            let key = (column.surface_pos.x, column.surface_pos.z);
            columns.insert(key, column);
        }
    } else {
        columns.clear();
    }
}

#[allow(clippy::too_many_arguments)]
fn crevasse_append_branch_columns<const N: usize>(
    columns: &mut alloc::collections::BTreeMap<(i32, i32), CrevasseColumn>,
    region: &FeatureRegion<N>,
    origin_surface_pos: Pos,
    branch_length: i32,
    carve_depth: i32,
    mut yaw: f32,
    twistiness: f32,
    tapering: f32,
    turn_factor: f32,
    max_width: i32,
    cursor_surface_search_range: i32,
    column_surface_search_range: i32,
    carvable: &BlockPredicate,
    random: &mut dyn RandomSource,
) {
    let mut cursor_x = origin_surface_pos.x as f64;
    let mut cursor_z = origin_surface_pos.z as f64;
    let mut previous_surface_y = origin_surface_pos.y;
    let mut yaw_acceleration = 0.0f32;
    for step in 0..branch_length {
        cursor_x += libm::cos(yaw as f64);
        cursor_z += libm::sin(yaw as f64);
        let turn_direction = random.next_gaussian() as f32;
        let turn_magnitude = random.next_float();
        let var35 = yaw_acceleration * 0.5f32;
        yaw_acceleration = var35 + turn_direction * turn_magnitude * twistiness;
        yaw += yaw_acceleration * turn_factor;
        let block_x = crate::math::mth_floor_f64(cursor_x);
        let block_z = crate::math::mth_floor_f64(cursor_z);
        let surface = crevasse_find_carvable_surface(
            region,
            Pos::new(block_x, previous_surface_y, block_z),
            cursor_surface_search_range,
            carvable,
        );
        if let Some(surface) = surface {
            let progress = step as f32 / branch_length as f32;
            let taper = 1.0f32 - progress * tapering;
            let radius = (max_width as f32 * 0.5f32 * taper).max(0.5f32);
            let radius_squared = radius * radius;
            let max_depth = ((carve_depth as f32 * taper) as i32).max(1);
            let expanded_radius = libm::ceilf(radius) as i32;
            for x in block_x - expanded_radius..=block_x + expanded_radius {
                for z in block_z - expanded_radius..=block_z + expanded_radius {
                    let dx = x - block_x;
                    let dz = z - block_z;
                    let length_sq = (dx as f32) * (dx as f32) + (dz as f32) * (dz as f32);
                    if length_sq > radius_squared {
                        continue;
                    }
                    let key = (x, z);
                    if columns.contains_key(&key) {
                        continue;
                    }
                    let column_surface = crevasse_find_carvable_surface(
                        region,
                        Pos::new(x, surface.pos.y, z),
                        column_surface_search_range,
                        carvable,
                    );
                    if let Some(cs) = column_surface {
                        let mut depth = 1;
                        let mut test_pos = cs.pos.below();
                        while depth < max_depth && carvable.test(region, test_pos) {
                            test_pos.y -= 1;
                            depth += 1;
                        }
                        columns.insert(
                            key,
                            CrevasseColumn {
                                surface_pos: cs.pos,
                                original_surface_block: cs.block,
                                depth: depth - 1,
                            },
                        );
                    }
                }
            }
            previous_surface_y = surface.pos.y;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn crevasse_seal_external_sides<const N: usize>(
    region: &mut FeatureRegion<N>,
    columns: &alloc::collections::BTreeMap<(i32, i32), CrevasseColumn>,
    column: &CrevasseColumn,
    pos: Pos,
    placement_block: u16,
    acceptable_barrier: &BlockPredicate,
) {
    for facing in Direction::HORIZONTAL {
        let neighbor_pos = pos.relative(facing);
        if !acceptable_barrier.test(region, neighbor_pos) {
            let neighbor_column = columns.get(&(neighbor_pos.x, neighbor_pos.z));
            if neighbor_column
                .map(|c| !c.contains_y(pos.y))
                .unwrap_or(true)
            {
                let neighbor_block =
                    region.get_block(neighbor_pos.x, neighbor_pos.y, neighbor_pos.z);
                if !same_block(neighbor_block, placement_block) {
                    region.set_block_pos(neighbor_pos, column.original_surface_block);
                }
            }
        }
    }
}

fn crevasse_seal_filled_bottom<const N: usize>(
    region: &mut FeatureRegion<N>,
    column: &CrevasseColumn,
    pos: Pos,
    fill_block: u16,
    acceptable_barrier: &BlockPredicate,
) {
    let below_pos = pos.below();
    if !acceptable_barrier.test(region, below_pos) {
        let below_block = region.get_block(below_pos.x, below_pos.y, below_pos.z);
        if !same_block(below_block, fill_block) {
            region.set_block_pos(below_pos, column.original_surface_block);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn crevasse_carve_column<const N: usize>(
    region: &mut FeatureRegion<N>,
    columns: &alloc::collections::BTreeMap<(i32, i32), CrevasseColumn>,
    column: &CrevasseColumn,
    fill_level: i32,
    fill_block_provider: &super::providers::StateProvider,
    surface_block_provider: &super::providers::StateProvider,
    acceptable_barrier: &BlockPredicate,
    random: &mut dyn RandomSource,
) {
    let air = blocks::default_state("air");
    let carve_min_y = column.bottom_y();
    let mut carved_any = false;
    let mut carve_pos = column.surface_pos;
    while carve_pos.y >= carve_min_y {
        let fill_block = fill_block_provider.get_optional_state(region, random, carve_pos);
        let should_fill = fill_block.is_some() && carve_pos.y <= fill_level;
        if !should_fill && crevasse_would_expose_side_liquid(region, carve_pos) {
            break;
        }
        let placement_block = if should_fill {
            fill_block.unwrap()
        } else {
            air
        };
        crevasse_seal_external_sides(
            region,
            columns,
            column,
            carve_pos,
            placement_block,
            acceptable_barrier,
        );
        region.set_block_pos(
            carve_pos,
            if should_fill {
                fill_block.unwrap()
            } else {
                air
            },
        );
        if should_fill && carve_pos.y == carve_min_y {
            crevasse_seal_filled_bottom(
                region,
                column,
                carve_pos,
                placement_block,
                acceptable_barrier,
            );
        }
        carved_any = true;
        carve_pos.y -= 1;
    }
    if carved_any {
        if let Some(state) =
            surface_block_provider.get_optional_state(region, random, column.surface_pos)
        {
            region.set_block_pos(column.surface_pos, state);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn place_crevasse<const N: usize>(
    max_width: i32,
    max_length: i32,
    min_footprint: i32,
    cursor_surface_search_range: i32,
    column_surface_search_range: i32,
    twistiness: f32,
    tapering: f32,
    turn_factor: f32,
    carve_depth_provider: &IntProvider,
    fill_depth_provider: &IntProvider,
    surface_block_provider: &super::providers::StateProvider,
    fill_block_provider: &super::providers::StateProvider,
    carvable_blocks: &BlockPredicate,
    acceptable_barrier: &BlockPredicate,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    let carve_depth = carve_depth_provider.sample(random);
    if origin.y <= region.min_y + carve_depth {
        return false;
    }
    let branch_length = max_length / 2;
    let yaw = random.next_float() * ((core::f64::consts::PI * 2.0) as f32);
    let fill_depth = fill_depth_provider.sample(random);
    let mut columns: alloc::collections::BTreeMap<(i32, i32), CrevasseColumn> =
        alloc::collections::BTreeMap::new();
    for direction in 0..2 {
        crevasse_append_branch_columns(
            &mut columns,
            region,
            origin,
            branch_length,
            carve_depth,
            yaw + direction as f32 * core::f32::consts::PI,
            twistiness,
            tapering,
            turn_factor,
            max_width,
            cursor_surface_search_range,
            column_surface_search_range,
            carvable_blocks,
            random,
        );
    }
    crevasse_remove_disconnected_columns(&mut columns, origin);
    if (columns.len() as i32) < min_footprint {
        return false;
    }
    let fill_level = crevasse_get_fill_level(&columns, origin.y, fill_depth);
    let sorted: Vec<CrevasseColumn> = columns.values().cloned().collect();
    for column in sorted {
        let columns_ro = &columns;
        crevasse_carve_column(
            region,
            columns_ro,
            &column,
            fill_level,
            fill_block_provider,
            surface_block_provider,
            acceptable_barrier,
            random,
        );
    }
    true
}

// ---------------------------------------------------------------------------
// Geode
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub(crate) fn place_geode<const N: usize>(
    blocks_cfg: &GeodeBlocks,
    layers: &GeodeLayers,
    crack: &GeodeCrack,
    use_potential_placements_chance: f64,
    use_alternate_layer0_chance: f64,
    placements_require_layer0_alternate: bool,
    outer_wall_distance: &IntProvider,
    distribution_points: &IntProvider,
    point_offset: &IntProvider,
    min_gen_offset: i32,
    max_gen_offset: i32,
    noise_multiplier: f64,
    invalid_blocks_threshold: i32,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    let mut points: Vec<(Pos, i32)> = Vec::new();
    let num_points = distribution_points.sample(random);
    let mut geode_random =
        crate::math::PositionalRandom::Legacy(crate::math::LegacyRandom::new(region.seed));
    let noise = crate::noise::NormalNoise::create_parity(-4, &[1.0], &mut geode_random);
    let mut crack_points: Vec<Pos> = Vec::new();
    let crack_size_adjustment = num_points as f64 / outer_wall_distance.max_inclusive() as f64;
    let inner_air = 1.0 / libm::sqrt(layers.filling);
    let innermost_block_layer = 1.0 / libm::sqrt(layers.inner_layer + crack_size_adjustment);
    let inner_crust = 1.0 / libm::sqrt(layers.middle_layer + crack_size_adjustment);
    let outer_crust = 1.0 / libm::sqrt(layers.outer_layer + crack_size_adjustment);
    let crack_size = 1.0
        / libm::sqrt(
            crack.base_crack_size
                + random.next_double() / 2.0
                + if num_points > 3 {
                    crack_size_adjustment
                } else {
                    0.0
                },
        );
    let should_generate_crack = (random.next_float() as f64) < crack.generate_crack_chance;
    let mut num_invalid_points = 0;
    for _ in 0..num_points {
        let x = outer_wall_distance.sample(random);
        let y = outer_wall_distance.sample(random);
        let z = outer_wall_distance.sample(random);
        let pos = Pos::new(origin.x + x, origin.y + y, origin.z + z);
        let state = region.get_block(pos.x, pos.y, pos.z);
        if blocks::is_air(state) || blocks_cfg.invalid_blocks.contains(state) {
            num_invalid_points += 1;
            if num_invalid_points > invalid_blocks_threshold {
                return false;
            }
        }
        points.push((pos, point_offset.sample(random)));
    }
    if should_generate_crack {
        let offset_index = random.next_int_bound(4);
        let crack_offset = num_points * 2 + 1;
        if offset_index == 0 {
            crack_points.push(Pos::new(origin.x + crack_offset, origin.y + 7, origin.z));
            crack_points.push(Pos::new(origin.x + crack_offset, origin.y + 5, origin.z));
            crack_points.push(Pos::new(origin.x + crack_offset, origin.y + 1, origin.z));
        } else if offset_index == 1 {
            crack_points.push(Pos::new(origin.x, origin.y + 7, origin.z + crack_offset));
            crack_points.push(Pos::new(origin.x, origin.y + 5, origin.z + crack_offset));
            crack_points.push(Pos::new(origin.x, origin.y + 1, origin.z + crack_offset));
        } else if offset_index == 2 {
            crack_points.push(Pos::new(
                origin.x + crack_offset,
                origin.y + 7,
                origin.z + crack_offset,
            ));
            crack_points.push(Pos::new(
                origin.x + crack_offset,
                origin.y + 5,
                origin.z + crack_offset,
            ));
            crack_points.push(Pos::new(
                origin.x + crack_offset,
                origin.y + 1,
                origin.z + crack_offset,
            ));
        } else {
            crack_points.push(Pos::new(origin.x, origin.y + 7, origin.z));
            crack_points.push(Pos::new(origin.x, origin.y + 5, origin.z));
            crack_points.push(Pos::new(origin.x, origin.y + 1, origin.z));
        }
    }
    let mut potential_crystal_placements: Vec<Pos> = Vec::new();
    let min_x = origin.x + min_gen_offset;
    let max_x = origin.x + max_gen_offset;
    let min_y = origin.y + min_gen_offset;
    let max_y = origin.y + max_gen_offset;
    let min_z = origin.z + min_gen_offset;
    let max_z = origin.z + max_gen_offset;
    let mut point_inside = Pos::new(min_x, min_y, min_z);
    while point_inside.z <= max_z {
        point_inside.y = min_y;
        while point_inside.y <= max_y {
            point_inside.x = min_x;
            while point_inside.x <= max_x {
                let noise_offset = noise.get(
                    point_inside.x as f64,
                    point_inside.y as f64,
                    point_inside.z as f64,
                ) as f64
                    * noise_multiplier;
                let mut dist_sum_shell = 0.0f64;
                for &(point, offset) in &points {
                    let dist = point_inside.dist_sqr_f64(point) + offset as f64;
                    dist_sum_shell += crate::math::inv_sqrt_f64(dist) + noise_offset;
                }
                let cannot = &blocks_cfg.cannot_replace;
                let can_replace = |state: u16| !cannot.contains(state);
                if dist_sum_shell.partial_cmp(&outer_crust) != Some(core::cmp::Ordering::Less) {
                    if dist_sum_shell >= inner_air {
                        if let Some(state) = blocks_cfg.filling_provider.get_optional_state(
                            region,
                            random,
                            point_inside,
                        ) {
                            geode_safe_set(region, point_inside, state, &can_replace);
                        }
                    } else {
                        let mut dist_sum_crack = 0.0f64;
                        for &point in &crack_points {
                            let dist =
                                point_inside.dist_sqr_f64(point) + crack.crack_point_offset as f64;
                            dist_sum_crack += crate::math::inv_sqrt_f64(dist) + noise_offset;
                        }
                        if should_generate_crack && dist_sum_crack >= crack_size {
                            geode_safe_set(
                                region,
                                point_inside,
                                blocks::default_state("air"),
                                &can_replace,
                            );
                        } else if dist_sum_shell >= innermost_block_layer {
                            let use_alternate =
                                (random.next_float() as f64) < use_alternate_layer0_chance;
                            let provider = if use_alternate {
                                &blocks_cfg.alternate_inner_layer_provider
                            } else {
                                &blocks_cfg.inner_layer_provider
                            };
                            if let Some(state) =
                                provider.get_optional_state(region, random, point_inside)
                            {
                                geode_safe_set(region, point_inside, state, &can_replace);
                            }
                            if (!placements_require_layer0_alternate || use_alternate)
                                && (random.next_float() as f64) < use_potential_placements_chance
                            {
                                potential_crystal_placements.push(point_inside);
                            }
                        } else if dist_sum_shell >= inner_crust {
                            if let Some(state) = blocks_cfg
                                .middle_layer_provider
                                .get_optional_state(region, random, point_inside)
                            {
                                geode_safe_set(region, point_inside, state, &can_replace);
                            }
                        } else if dist_sum_shell >= outer_crust {
                            if let Some(state) = blocks_cfg.outer_layer_provider.get_optional_state(
                                region,
                                random,
                                point_inside,
                            ) {
                                geode_safe_set(region, point_inside, state, &can_replace);
                            }
                        }
                    }
                }
                point_inside.x += 1;
            }
            point_inside.y += 1;
        }
        point_inside.z += 1;
    }
    for crystal_pos in potential_crystal_placements {
        if blocks_cfg.inner_placements.is_empty() {
            continue;
        }
        let idx = random.next_int_bound(blocks_cfg.inner_placements.len() as i32) as usize;
        let mut block_state = blocks_cfg.inner_placements[idx];
        for direction in Direction::VALUES {
            block_state = blocks::set_property_opt(
                block_state,
                "facing",
                match direction {
                    Direction::Down => "down",
                    Direction::Up => "up",
                    Direction::North => "north",
                    Direction::South => "south",
                    Direction::West => "west",
                    Direction::East => "east",
                },
            );
            let place_pos = crystal_pos.relative(direction);
            let place_state = region.get_block(place_pos.x, place_pos.y, place_pos.z);
            let source = blocks::fluid_state(place_state).is_source();
            block_state = blocks::set_property_opt(
                block_state,
                "waterlogged",
                if source { "true" } else { "false" },
            );
            if blocks::is_air(place_state)
                || (blocks::block_name(place_state) == "water"
                    && blocks::fluid_state(place_state).amount >= 8)
            {
                geode_safe_set(region, place_pos, block_state, &|s| {
                    !blocks_cfg.cannot_replace.contains(s)
                });
                break;
            }
        }
    }
    true
}

fn geode_safe_set<F: Fn(u16) -> bool, const N: usize>(
    region: &mut FeatureRegion<N>,
    pos: Pos,
    state: u16,
    can_replace: &F,
) {
    let current = region.get_block(pos.x, pos.y, pos.z);
    if can_replace(current) {
        region.set_block_pos(pos, state);
    }
}

// ---------------------------------------------------------------------------
// Fossil
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub(crate) fn place_fossil<const N: usize>(
    fossil_structures: &[alloc::string::String],
    overlay_structures: &[alloc::string::String],
    fossil_processors: &[TemplateProcessor],
    overlay_processors: &[TemplateProcessor],
    max_empty_corners_allowed: i32,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    let rotation = blocks::Rotation::VALUES[random.next_int_bound(4) as usize];
    let fossil_index = random.next_int_bound(fossil_structures.len() as i32) as usize;
    let fossil_base =
        match crate::generated::template_data::template_by_name(&fossil_structures[fossil_index]) {
            Some(t) => t,
            None => return false,
        };
    let fossil_overlay = match crate::generated::template_data::template_by_name(
        &overlay_structures[fossil_index],
    ) {
        Some(t) => t,
        None => return false,
    };
    let chunk_x = origin.x >> 4;
    let chunk_z = origin.z >> 4;
    let chunk_min_x = chunk_x * 16;
    let chunk_min_z = chunk_z * 16;
    let chunk_max_x = chunk_min_x + 15;
    let chunk_max_z = chunk_min_z + 15;
    let bounding_box = BoundingBox {
        min_x: chunk_min_x - 16,
        min_y: region.min_y,
        min_z: chunk_min_z - 16,
        max_x: chunk_max_x + 16,
        max_y: region.min_y + region.height - 1,
        max_z: chunk_max_z + 16,
    };
    let size = template_size_rotated(fossil_base, rotation);
    let low_corner = Pos::new(origin.x - size[0] / 2, origin.y, origin.z - size[2] / 2);
    let mut lowest_surface_y = origin.y;
    for xscan in 0..size[0] {
        for zscan in 0..size[2] {
            let h = region.get_height(
                HeightmapType::OceanFloorWg,
                low_corner.x + xscan,
                low_corner.z + zscan,
            );
            if h < lowest_surface_y {
                lowest_surface_y = h;
            }
        }
    }
    let target_y = (lowest_surface_y - 15 - random.next_int_bound(10)).max(region.min_y + 10);
    let target_pos = get_zero_position_with_transform(
        Pos::new(low_corner.x, target_y, low_corner.z),
        blocks::Mirror::None,
        rotation,
        fossil_base.size[0],
        fossil_base.size[2],
    );
    let bounds = template_bounding_box(
        fossil_base,
        target_pos,
        rotation,
        Pos::new(0, 0, 0),
        blocks::Mirror::None,
    );
    let mut empty_corners = 0;
    let xs = [bounds.min_x, bounds.max_x];
    let ys = [bounds.min_y, bounds.max_y];
    let zs = [bounds.min_z, bounds.max_z];
    for &x in &xs {
        for &y in &ys {
            for &z in &zs {
                let state = region.get_block(x, y, z);
                let name = blocks::block_name(state);
                if blocks::is_air(state) || name == "lava" || name == "water" {
                    empty_corners += 1;
                }
            }
        }
    }
    if empty_corners > max_empty_corners_allowed {
        return false;
    }
    let mut settings = PlaceSettings::new(random, rotation);
    settings.bounding_box = Some(bounding_box);
    settings.processors = fossil_processors.to_vec();
    place_template_in_region(fossil_base, target_pos, region, &mut settings);
    settings.processors = overlay_processors.to_vec();
    place_template_in_region(fossil_overlay, target_pos, region, &mut settings);
    true
}

// ---------------------------------------------------------------------------
// Monster room
// ---------------------------------------------------------------------------

fn monster_room_safe_set<const N: usize>(region: &mut FeatureRegion<N>, pos: Pos, state: u16) {
    let current = region.get_block(pos.x, pos.y, pos.z);
    if !blocks::is_in_tag(current, "features_cannot_replace") {
        region.set_block_pos(pos, state);
    }
}

fn monster_room_reorient<const N: usize>(
    region: &FeatureRegion<N>,
    pos: Pos,
    block_state: u16,
) -> u16 {
    let mut solid_neighbor: Option<Direction> = None;
    for direction in Direction::HORIZONTAL {
        let relative = pos.relative(direction);
        let state = region.get_block(relative.x, relative.y, relative.z);
        if blocks::block_name(state) == "chest" {
            return block_state;
        }
        if blocks::is_solid_render(state) {
            if solid_neighbor.is_some() {
                solid_neighbor = None;
                break;
            }
            solid_neighbor = Some(direction);
        }
    }
    if let Some(neighbor) = solid_neighbor {
        return blocks::set_property_opt(
            block_state,
            "facing",
            direction_name(neighbor.opposite()),
        );
    }
    let mut lock_dir =
        Direction::from_name(blocks::property(block_state, "facing").unwrap_or("north"));
    let mut relative = pos.relative(lock_dir);
    let mut st = region.get_block(relative.x, relative.y, relative.z);
    if blocks::is_solid_render(st) {
        lock_dir = lock_dir.opposite();
        relative = pos.relative(lock_dir);
        st = region.get_block(relative.x, relative.y, relative.z);
    }
    if blocks::is_solid_render(st) {
        lock_dir = lock_dir.clockwise();
        relative = pos.relative(lock_dir);
        st = region.get_block(relative.x, relative.y, relative.z);
    }
    if blocks::is_solid_render(st) {
        lock_dir = lock_dir.opposite();
    }
    blocks::set_property_opt(block_state, "facing", direction_name(lock_dir))
}

fn direction_name(d: Direction) -> &'static str {
    match d {
        Direction::Down => "down",
        Direction::Up => "up",
        Direction::North => "north",
        Direction::South => "south",
        Direction::West => "west",
        Direction::East => "east",
    }
}

pub(crate) fn place_monster_room<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    let cave_air = blocks::default_state("cave_air");
    let xr = random.next_int_bound(2) + 2;
    let min_x = -xr - 1;
    let max_x = xr + 1;
    let zr = random.next_int_bound(2) + 2;
    let min_z = -zr - 1;
    let max_z = zr + 1;
    let mut hole_count = 0;
    for dx in min_x..=max_x {
        for dy in -1..=4 {
            for dz in min_z..=max_z {
                let hole_pos = Pos::new(origin.x + dx, origin.y + dy, origin.z + dz);
                let state = region.get_block(hole_pos.x, hole_pos.y, hole_pos.z);
                let solid = blocks::is_solid(state);
                if dy == -1 && !solid {
                    return false;
                }
                if dy == 4 && !solid {
                    return false;
                }
                if (dx == min_x || dx == max_x || dz == min_z || dz == max_z)
                    && dy == 0
                    && blocks::is_air(state)
                {
                    let above = Pos::new(hole_pos.x, hole_pos.y + 1, hole_pos.z);
                    if blocks::is_air(region.get_block(above.x, above.y, above.z)) {
                        hole_count += 1;
                    }
                }
            }
        }
    }
    if !(1..=5).contains(&hole_count) {
        return false;
    }
    for dx in min_x..=max_x {
        let mut dy = 3;
        while dy >= -1 {
            for dz in min_z..=max_z {
                let wall_block = Pos::new(origin.x + dx, origin.y + dy, origin.z + dz);
                let wall_state = region.get_block(wall_block.x, wall_block.y, wall_block.z);
                if dx == min_x || dy == -1 || dz == min_z || dx == max_x || dy == 4 || dz == max_z {
                    let below = wall_block.below();
                    let below_state = region.get_block(below.x, below.y, below.z);
                    if wall_block.y >= region.min_y && !blocks::is_solid(below_state) {
                        region.set_block_pos(wall_block, cave_air);
                    } else if blocks::is_solid(wall_state)
                        && blocks::block_name(wall_state) != "chest"
                    {
                        if dy == -1 && random.next_int_bound(4) != 0 {
                            monster_room_safe_set(
                                region,
                                wall_block,
                                blocks::default_state("mossy_cobblestone"),
                            );
                        } else {
                            monster_room_safe_set(
                                region,
                                wall_block,
                                blocks::default_state("cobblestone"),
                            );
                        }
                    }
                } else if blocks::block_name(wall_state) != "chest"
                    && blocks::block_name(wall_state) != "spawner"
                {
                    monster_room_safe_set(region, wall_block, cave_air);
                }
            }
            dy -= 1;
        }
    }
    for _ in 0..2 {
        for _ in 0..3 {
            let xc = origin.x + random.next_int_bound(xr * 2 + 1) - xr;
            let yc = origin.y;
            let zc = origin.z + random.next_int_bound(zr * 2 + 1) - zr;
            let chest_pos = Pos::new(xc, yc, zc);
            if blocks::is_air(region.get_block(chest_pos.x, chest_pos.y, chest_pos.z)) {
                let mut wall_count = 0;
                for direction in Direction::HORIZONTAL {
                    let n = chest_pos.relative(direction);
                    if blocks::is_solid(region.get_block(n.x, n.y, n.z)) {
                        wall_count += 1;
                    }
                }
                if wall_count == 1 {
                    let chest_default = blocks::default_state("chest");
                    let reoriented = monster_room_reorient(region, chest_pos, chest_default);
                    monster_room_safe_set(region, chest_pos, reoriented);
                    let _ = random.next_long();
                    break;
                }
            }
        }
    }
    monster_room_safe_set(region, origin, blocks::default_state("spawner"));
    // SpawnerBlockEntity#setEntityId consumes randomEntityId's nextInt(4).
    let _ = random.next_int_bound(4);
    true
}

// ---------------------------------------------------------------------------
// Sculk patch / SculkSpreader
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct SculkCursor {
    pos: Pos,
    charge: i32,
    update_delay: i32,
    decay_delay: i32,
    facings: Option<Vec<Direction>>,
}

struct SculkSpreader {
    is_world_generation: bool,
    growth_spawn_cost: i32,
    no_growth_radius: i32,
    charge_decay_rate: i32,
    additional_decay_rate: i32,
    cursors: Vec<SculkCursor>,
}

impl SculkSpreader {
    fn create_world_gen() -> Self {
        Self {
            is_world_generation: true,
            growth_spawn_cost: 50,
            no_growth_radius: 1,
            charge_decay_rate: 5,
            additional_decay_rate: 10,
            cursors: Vec::new(),
        }
    }
    fn add_cursors(&mut self, start_pos: Pos, mut charge: i32) {
        while charge > 0 {
            let current = charge.min(1000);
            if self.cursors.len() < 32 {
                self.cursors.push(SculkCursor {
                    pos: start_pos,
                    charge: current,
                    update_delay: 0,
                    decay_delay: 1,
                    facings: None,
                });
            }
            charge -= current;
        }
    }
    fn clear(&mut self) {
        self.cursors.clear();
    }
    fn update_cursors<const N: usize>(
        &mut self,
        region: &mut FeatureRegion<N>,
        origin_pos: Pos,
        random: &mut dyn RandomSource,
        spread_veins: bool,
    ) {
        if self.cursors.is_empty() {
            return;
        }
        let old = core::mem::take(&mut self.cursors);
        let mut processed = Vec::with_capacity(old.len());
        for mut cursor in old {
            let dx = (cursor.pos.x - origin_pos.x).abs();
            let dy = (cursor.pos.y - origin_pos.y).abs();
            let dz = (cursor.pos.z - origin_pos.z).abs();
            if dx.max(dy).max(dz) > 1024 {
                continue;
            }
            sculk_cursor_update(&mut cursor, region, origin_pos, random, self, spread_veins);
            if cursor.charge > 0 {
                processed.push(cursor);
            }
        }
        self.cursors = processed;
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SculkBehaviorKind {
    Default,
    Sculk,
    Vein,
}

fn sculk_behavior_kind(state: u16) -> SculkBehaviorKind {
    let name = blocks::block_name(state);
    if name == "sculk" {
        SculkBehaviorKind::Sculk
    } else if name == "sculk_vein" {
        SculkBehaviorKind::Vein
    } else {
        SculkBehaviorKind::Default
    }
}

fn sculk_face_prop(d: Direction) -> &'static str {
    match d {
        Direction::Down => "down",
        Direction::Up => "up",
        Direction::North => "north",
        Direction::South => "south",
        Direction::West => "west",
        Direction::East => "east",
    }
}

fn sculk_has_face(state: u16, dir: Direction) -> bool {
    blocks::property(state, sculk_face_prop(dir)) == Some("true")
}

fn sculk_available_faces(state: u16) -> Vec<Direction> {
    if blocks::block_name(state) != "sculk_vein" {
        return Vec::new();
    }
    let mut out = Vec::new();
    for d in Direction::VALUES {
        if sculk_has_face(state, d) {
            out.push(d);
        }
    }
    out
}

fn sculk_can_attach_to<const N: usize>(
    _region: &FeatureRegion<N>,
    direction_towards_neighbor: Direction,
    neighbor_pos: Pos,
    neighbor_state: u16,
) -> bool {
    let _ = neighbor_pos;
    blocks::can_attach_to(neighbor_state, direction_towards_neighbor.opposite())
}

fn sculk_can_attach<const N: usize>(
    region: &FeatureRegion<N>,
    pos: Pos,
    direction: Direction,
) -> bool {
    let np = pos.relative(direction);
    let ns = region.get_block(np.x, np.y, np.z);
    sculk_can_attach_to(region, direction, np, ns)
}

fn sculk_is_valid_placement<const N: usize>(
    region: &FeatureRegion<N>,
    old_state: u16,
    placement_pos: Pos,
    placement_dir: Direction,
) -> bool {
    if !(blocks::block_name(old_state) != "sculk_vein" || !sculk_has_face(old_state, placement_dir))
    {
        return false;
    }
    let np = placement_pos.relative(placement_dir);
    let ns = region.get_block(np.x, np.y, np.z);
    sculk_can_attach_to(region, placement_dir, np, ns)
}

fn sculk_state_can_be_replaced<const N: usize>(
    region: &FeatureRegion<N>,
    source_pos: Pos,
    placement_pos: Pos,
    placement_dir: Direction,
    existing_state: u16,
) -> bool {
    let against_pos = placement_pos.relative(placement_dir);
    let against_state = region.get_block(against_pos.x, against_pos.y, against_pos.z);
    let an = blocks::block_name(against_state);
    if an == "sculk" || an == "sculk_catalyst" || an == "moving_piston" {
        return false;
    }
    if source_pos.dist_manhattan(placement_pos) == 2 {
        let neighbor_pos = source_pos.relative(placement_dir.opposite());
        let ns = region.get_block(neighbor_pos.x, neighbor_pos.y, neighbor_pos.z);
        if blocks::is_face_sturdy(ns, placement_dir) {
            return false;
        }
    }
    let fluid = blocks::fluid_state(existing_state);
    if !fluid.is_empty() && !(fluid.is_water() && fluid.is_source()) {
        return false;
    }
    if blocks::is_in_tag(existing_state, "fire") {
        return false;
    }
    let super_ok = blocks::is_air(existing_state)
        || blocks::block_name(existing_state) == "sculk_vein"
        || (blocks::block_name(existing_state) == "water" && fluid.is_source());
    blocks::can_be_replaced(existing_state) || super_ok
}

fn sculk_spread_pos(
    ty: u8,
    pos: Pos,
    spread_dir: Direction,
    from_face: Direction,
) -> (Pos, Direction) {
    match ty {
        0 => (pos, spread_dir),
        1 => (pos.relative(spread_dir), from_face),
        _ => (
            pos.relative(spread_dir).relative(from_face),
            spread_dir.opposite(),
        ),
    }
}

fn sculk_get_state_for_placement<const N: usize>(
    region: &FeatureRegion<N>,
    old_state: u16,
    placement_pos: Pos,
    placement_dir: Direction,
) -> Option<u16> {
    if !sculk_is_valid_placement(region, old_state, placement_pos, placement_dir) {
        return None;
    }
    let mut new_state = if blocks::block_name(old_state) == "sculk_vein" {
        old_state
    } else if blocks::fluid_state(old_state).is_water()
        && blocks::fluid_state(old_state).is_source()
    {
        blocks::set_property_opt(blocks::default_state("sculk_vein"), "waterlogged", "true")
    } else {
        blocks::default_state("sculk_vein")
    };
    new_state = blocks::set_property_opt(new_state, sculk_face_prop(placement_dir), "true");
    Some(new_state)
}

fn sculk_can_spread_into<const N: usize>(
    region: &FeatureRegion<N>,
    source_pos: Pos,
    spread_pos: Pos,
    face: Direction,
    existing_state: u16,
) -> bool {
    sculk_state_can_be_replaced(region, source_pos, spread_pos, face, existing_state)
        && sculk_is_valid_placement(region, existing_state, spread_pos, face)
}

fn sculk_spread_from_face_toward_direction<const N: usize>(
    state: u16,
    region: &mut FeatureRegion<N>,
    pos: Pos,
    from_face: Direction,
    spread_dir: Direction,
    is_other_block_valid: bool,
    spread_types: &[u8],
) -> bool {
    if spread_dir.axis() == from_face.axis() {
        return false;
    }
    if !(is_other_block_valid
        || (sculk_has_face(state, from_face) && !sculk_has_face(state, spread_dir)))
    {
        return false;
    }
    for &ty in spread_types {
        let (spread_pos, face) = sculk_spread_pos(ty, pos, spread_dir, from_face);
        let existing = region.get_block(spread_pos.x, spread_pos.y, spread_pos.z);
        if sculk_can_spread_into(region, pos, spread_pos, face, existing) {
            if let Some(new_state) =
                sculk_get_state_for_placement(region, existing, spread_pos, face)
            {
                region.mark_pos(spread_pos);
                region.set_block_pos(spread_pos, new_state);
                return true;
            }
        }
    }
    false
}

fn sculk_spread_all<const N: usize>(
    state: u16,
    region: &mut FeatureRegion<N>,
    pos: Pos,
    spread_types: &[u8],
) -> i64 {
    let is_other = blocks::block_name(state) != "sculk_vein";
    let mut count = 0i64;
    for face_dir in Direction::VALUES {
        if !(is_other || sculk_has_face(state, face_dir)) {
            continue;
        }
        for spread_dir in Direction::VALUES {
            if sculk_spread_from_face_toward_direction(
                state,
                region,
                pos,
                face_dir,
                spread_dir,
                is_other,
                spread_types,
            ) {
                count += 1;
            }
        }
    }
    count
}

const SCULK_VEIN_SPREAD_TYPES: [u8; 3] = [0, 1, 2];
const SCULK_SAME_SPACE_TYPES: [u8; 1] = [0];

fn sculk_vein_regrow<const N: usize>(
    region: &mut FeatureRegion<N>,
    pos: Pos,
    existing_state: u16,
    faces: &[Direction],
) -> bool {
    let mut new_state = blocks::default_state("sculk_vein");
    let mut has_face = false;
    for &face in faces {
        if sculk_can_attach(region, pos, face) {
            new_state = blocks::set_property_opt(new_state, sculk_face_prop(face), "true");
            has_face = true;
        }
    }
    if !has_face {
        return false;
    }
    if !blocks::fluid_state(existing_state).is_empty() {
        new_state = blocks::set_property_opt(new_state, "waterlogged", "true");
    }
    region.set_block_pos(pos, new_state);
    true
}

fn sculk_vein_has_substrate_access<const N: usize>(
    region: &FeatureRegion<N>,
    state: u16,
    pos: Pos,
) -> bool {
    if blocks::block_name(state) != "sculk_vein" {
        return false;
    }
    for dir in Direction::VALUES {
        if sculk_has_face(state, dir) {
            let np = pos.relative(dir);
            let ns = region.get_block(np.x, np.y, np.z);
            if blocks::is_in_tag(ns, "sculk_replaceable") {
                return true;
            }
        }
    }
    false
}

fn sculk_vein_on_discharged<const N: usize>(region: &mut FeatureRegion<N>, state: u16, pos: Pos) {
    if blocks::block_name(state) == "sculk_vein" {
        let mut state = state;
        for dir in Direction::VALUES {
            let prop = sculk_face_prop(dir);
            if blocks::property(state, prop) == Some("true") {
                let np = pos.relative(dir);
                let ns = region.get_block(np.x, np.y, np.z);
                if blocks::block_name(ns) == "sculk" {
                    state = blocks::with_property(state, prop, "false");
                }
            }
        }
        if sculk_available_faces(state).is_empty() {
            let fluid = region.get_fluid(pos.x, pos.y, pos.z);
            state = if fluid.is_empty() {
                blocks::default_state("air")
            } else {
                blocks::default_state("water")
            };
        }
        region.set_block_pos(pos, state);
    }
}

fn sculk_default_attempt_spread_vein<const N: usize>(
    state: u16,
    facings: &Option<Vec<Direction>>,
    region: &mut FeatureRegion<N>,
    pos: Pos,
) -> bool {
    match facings {
        None => sculk_spread_all(state, region, pos, &SCULK_SAME_SPACE_TYPES) > 0,
        Some(faces) if !faces.is_empty() => {
            if !blocks::is_air(state)
                && !(blocks::fluid_state(state).is_water()
                    && blocks::fluid_state(state).is_source())
            {
                return false;
            }
            sculk_vein_regrow(region, pos, state, faces)
        }
        Some(_) => sculk_spread_all(state, region, pos, &SCULK_VEIN_SPREAD_TYPES) > 0,
    }
}

fn sculk_place_growth_check<const N: usize>(region: &FeatureRegion<N>, pos: Pos) -> bool {
    let above = pos.above();
    let state_above = region.get_block(above.x, above.y, above.z);
    if blocks::is_air(state_above)
        || (blocks::block_name(state_above) == "water"
            && blocks::fluid_state(state_above).is_source())
    {
        let mut count = 0;
        for x in pos.x - 4..=pos.x + 4 {
            for y in pos.y..=pos.y + 2 {
                for z in pos.z - 4..=pos.z + 4 {
                    let s = region.get_block(x, y, z);
                    if blocks::is_in_tag(s, "sculk_growth_inhibitors") {
                        count += 1;
                        if count > 2 {
                            return false;
                        }
                    }
                }
            }
        }
        true
    } else {
        false
    }
}

fn sculk_random_growth_state<const N: usize>(
    region: &FeatureRegion<N>,
    pos: Pos,
    random: &mut dyn RandomSource,
    can_place_shriekers: bool,
    is_world_gen: bool,
) -> u16 {
    let mut state;
    if can_place_shriekers && random.next_int_bound(11) == 0 {
        state = blocks::default_state("sculk_shrieker");
        state = blocks::set_property_opt(
            state,
            "can_summon",
            if is_world_gen { "true" } else { "false" },
        );
    } else {
        state = blocks::default_state("sculk_sensor");
    }
    if blocks::property(state, "waterlogged").is_some()
        && !region.get_fluid(pos.x, pos.y, pos.z).is_empty()
    {
        state = blocks::set_property_opt(state, "waterlogged", "true");
    }
    state
}

fn sculk_decay_penalty(spreader: &SculkSpreader, pos: Pos, origin_pos: Pos, charge: i32) -> i32 {
    let no_growth_radius = spreader.no_growth_radius;
    let outer_distance_squared = {
        let d = libm::sqrt(pos.dist_sqr_f64(origin_pos)) as f32;
        let v = d - no_growth_radius as f32;
        v * v
    };
    let max_reach_squared = (24 - no_growth_radius) * (24 - no_growth_radius);
    let distance_factor = (1.0f32).min(outer_distance_squared / max_reach_squared as f32);
    1i32.max((charge as f32 * distance_factor * 0.5f32) as i32)
}

fn sculk_vein_attempt_place_sculk<const N: usize>(
    spreader: &SculkSpreader,
    region: &mut FeatureRegion<N>,
    pos: Pos,
    random: &mut dyn RandomSource,
    state: u16,
) -> bool {
    let mut support_dirs = Direction::VALUES;
    shuffle(&mut support_dirs, random);
    for support in support_dirs {
        if !sculk_has_face(state, support) {
            continue;
        }
        let support_pos = pos.relative(support);
        let support_state = region.get_block(support_pos.x, support_pos.y, support_pos.z);
        if blocks::is_in_tag(support_state, "sculk_replaceable_world_gen") {
            let default_sculk = blocks::default_state("sculk");
            region.set_block_pos(support_pos, default_sculk);
            sculk_spread_all(default_sculk, region, support_pos, &SCULK_VEIN_SPREAD_TYPES);
            let skip = support.opposite();
            for vein_blocks in Direction::VALUES {
                if vein_blocks != skip {
                    let vein_pos = support_pos.relative(vein_blocks);
                    let possible = region.get_block(vein_pos.x, vein_pos.y, vein_pos.z);
                    if blocks::block_name(possible) == "sculk_vein" {
                        sculk_vein_on_discharged(region, possible, vein_pos);
                    }
                }
            }
            return true;
        }
    }
    let _ = spreader;
    false
}

#[allow(clippy::too_many_arguments)]
fn sculk_behavior_attempt_use_charge<const N: usize>(
    kind: SculkBehaviorKind,
    cursor: &mut SculkCursor,
    region: &mut FeatureRegion<N>,
    origin_pos: Pos,
    random: &mut dyn RandomSource,
    spreader: &SculkSpreader,
    spread_veins: bool,
    current_state: u16,
) -> i32 {
    match kind {
        SculkBehaviorKind::Default => {
            if cursor.decay_delay > 0 {
                cursor.charge
            } else {
                0
            }
        }
        SculkBehaviorKind::Sculk => {
            let charge = cursor.charge;
            if charge != 0 && random.next_int_bound(spreader.charge_decay_rate) == 0 {
                let charge_pos = cursor.pos;
                let is_close = charge_pos.dist_sqr_f64(origin_pos)
                    < (spreader.no_growth_radius as f64) * (spreader.no_growth_radius as f64);
                if !is_close && sculk_place_growth_check(region, charge_pos) {
                    let cost = spreader.growth_spawn_cost;
                    if random.next_int_bound(cost) < charge {
                        let growth_pos = charge_pos.above();
                        let growth_state = sculk_random_growth_state(
                            region,
                            growth_pos,
                            random,
                            true,
                            spreader.is_world_generation,
                        );
                        region.set_block_pos(growth_pos, growth_state);
                    }
                    (charge - cost).max(0)
                } else {
                    if random.next_int_bound(spreader.additional_decay_rate) != 0 {
                        charge
                    } else {
                        let penalty = if is_close {
                            1
                        } else {
                            sculk_decay_penalty(spreader, charge_pos, origin_pos, charge)
                        };
                        charge - penalty
                    }
                }
            } else {
                charge
            }
        }
        SculkBehaviorKind::Vein => {
            if spread_veins
                && sculk_vein_attempt_place_sculk(
                    spreader,
                    region,
                    cursor.pos,
                    random,
                    current_state,
                )
            {
                cursor.charge - 1
            } else if random.next_int_bound(spreader.charge_decay_rate) == 0 {
                libm::floorf(cursor.charge as f32 * 0.5f32) as i32
            } else {
                cursor.charge
            }
        }
    }
}

fn sculk_is_movement_unobstructed_dir<const N: usize>(
    region: &FeatureRegion<N>,
    from: Pos,
    direction: Direction,
) -> bool {
    let test_pos = from.relative(direction);
    let state = region.get_block(test_pos.x, test_pos.y, test_pos.z);
    !blocks::is_face_sturdy(state, direction.opposite())
}

fn sculk_is_movement_unobstructed<const N: usize>(
    region: &FeatureRegion<N>,
    from: Pos,
    to: Pos,
) -> bool {
    if from.dist_manhattan(to) == 1 {
        return true;
    }
    let dx = to.x - from.x;
    let dy = to.y - from.y;
    let dz = to.z - from.z;
    let dir_x = if dx < 0 {
        Direction::West
    } else {
        Direction::East
    };
    let dir_y = if dy < 0 {
        Direction::Down
    } else {
        Direction::Up
    };
    let dir_z = if dz < 0 {
        Direction::North
    } else {
        Direction::South
    };
    if dx == 0 {
        sculk_is_movement_unobstructed_dir(region, from, dir_y)
            || sculk_is_movement_unobstructed_dir(region, from, dir_z)
    } else if dy == 0 {
        sculk_is_movement_unobstructed_dir(region, from, dir_x)
            || sculk_is_movement_unobstructed_dir(region, from, dir_z)
    } else {
        sculk_is_movement_unobstructed_dir(region, from, dir_x)
            || sculk_is_movement_unobstructed_dir(region, from, dir_y)
    }
}

fn sculk_non_corner_offsets() -> Vec<Pos> {
    let mut list = Vec::with_capacity(18);
    for z in -1..=1 {
        for y in -1..=1 {
            for x in -1..=1 {
                let p = Pos::new(x, y, z);
                if (x == 0 || y == 0 || z == 0) && !(x == 0 && y == 0 && z == 0) {
                    list.push(p);
                }
            }
        }
    }
    list
}

fn sculk_get_valid_movement_pos<const N: usize>(
    region: &FeatureRegion<N>,
    pos: Pos,
    random: &mut dyn RandomSource,
    origin_pos: Pos,
    spreader: &SculkSpreader,
) -> Option<Pos> {
    let mut offsets = sculk_non_corner_offsets();
    shuffle(&mut offsets, random);
    let mut sculk_position = pos;
    for offset in offsets {
        let neighbour = Pos::new(pos.x + offset.x, pos.y + offset.y, pos.z + offset.z);
        let can_move = if !spreader.is_world_generation {
            true
        } else {
            let dx = origin_pos.x - neighbour.x;
            let dz = origin_pos.z - neighbour.z;
            dx * dx + dz * dz <= 144
        };
        if !can_move {
            continue;
        }
        let transferee = region.get_block(neighbour.x, neighbour.y, neighbour.z);
        if matches!(
            sculk_behavior_kind(transferee),
            SculkBehaviorKind::Sculk | SculkBehaviorKind::Vein
        ) && sculk_is_movement_unobstructed(region, pos, neighbour)
        {
            sculk_position = neighbour;
            if sculk_vein_has_substrate_access(region, transferee, neighbour) {
                break;
            }
        }
    }
    if sculk_position == pos {
        None
    } else {
        Some(sculk_position)
    }
}

fn sculk_cursor_update<const N: usize>(
    cursor: &mut SculkCursor,
    region: &mut FeatureRegion<N>,
    origin_pos: Pos,
    random: &mut dyn RandomSource,
    spreader: &SculkSpreader,
    spread_veins: bool,
) {
    if cursor.charge <= 0 {
        return;
    }
    if cursor.update_delay > 0 {
        cursor.update_delay -= 1;
        return;
    }
    let mut current_state = region.get_block(cursor.pos.x, cursor.pos.y, cursor.pos.z);
    let mut kind = sculk_behavior_kind(current_state);
    let spread_ok = if spread_veins {
        match kind {
            SculkBehaviorKind::Default => sculk_default_attempt_spread_vein(
                current_state,
                &cursor.facings,
                region,
                cursor.pos,
            ),
            SculkBehaviorKind::Sculk | SculkBehaviorKind::Vein => {
                sculk_spread_all(current_state, region, cursor.pos, &SCULK_VEIN_SPREAD_TYPES) > 0
            }
        }
    } else {
        false
    };
    if spread_ok && kind != SculkBehaviorKind::Sculk {
        // canChangeBlockStateOnSpread is false only for SculkBlock.
        current_state = region.get_block(cursor.pos.x, cursor.pos.y, cursor.pos.z);
        kind = sculk_behavior_kind(current_state);
    }
    cursor.charge = sculk_behavior_attempt_use_charge(
        kind,
        cursor,
        region,
        origin_pos,
        random,
        spreader,
        spread_veins,
        current_state,
    );
    if cursor.charge <= 0 {
        if kind == SculkBehaviorKind::Vein {
            sculk_vein_on_discharged(region, current_state, cursor.pos);
        }
        return;
    }
    let transfer_pos =
        sculk_get_valid_movement_pos(region, cursor.pos, random, origin_pos, spreader);
    if let Some(tp) = transfer_pos {
        if kind == SculkBehaviorKind::Vein {
            sculk_vein_on_discharged(region, current_state, cursor.pos);
        }
        cursor.pos = tp;
        current_state = region.get_block(tp.x, tp.y, tp.z);
    } else if spreader.is_world_generation {
        if kind == SculkBehaviorKind::Vein {
            sculk_vein_on_discharged(region, current_state, cursor.pos);
        }
        cursor.charge = 0;
        return;
    }
    let new_kind = sculk_behavior_kind(current_state);
    if matches!(new_kind, SculkBehaviorKind::Sculk | SculkBehaviorKind::Vein) {
        cursor.facings = Some(sculk_available_faces(current_state));
    }
    cursor.decay_delay = if kind == SculkBehaviorKind::Default {
        (cursor.decay_delay - 1).max(0)
    } else {
        1
    };
    cursor.update_delay = 1;
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn place_sculk_patch<const N: usize>(
    charge_count: i32,
    amount_per_charge: i32,
    spread_attempts: i32,
    growth_rounds: i32,
    spread_rounds: i32,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    let start = region.get_block(origin.x, origin.y, origin.z);
    let start_name = blocks::block_name(start);
    let can_spread = if matches!(
        sculk_behavior_kind(start),
        SculkBehaviorKind::Sculk | SculkBehaviorKind::Vein
    ) {
        true
    } else if !blocks::is_air(start)
        && !(start_name == "water" && blocks::fluid_state(start).is_source())
    {
        false
    } else {
        let mut any = false;
        for dir in Direction::VALUES {
            let p = origin.relative(dir);
            let s = region.get_block(p.x, p.y, p.z);
            if blocks::collision_shape_is_full_block(s) {
                any = true;
                break;
            }
        }
        any
    };
    if !can_spread {
        return false;
    }
    let mut spreader = SculkSpreader::create_world_gen();
    let total_rounds = spread_rounds + growth_rounds;
    for round in 0..total_rounds {
        for _ in 0..charge_count {
            spreader.add_cursors(origin, amount_per_charge);
        }
        let spread_veins = round < spread_rounds;
        for _ in 0..spread_attempts {
            spreader.update_cursors(region, origin, random, spread_veins);
        }
        spreader.clear();
    }
    true
}
