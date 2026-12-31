//! Nether and End feature implementations from Minecraft 26.4.1.

use alloc::string::ToString;
use alloc::vec::Vec;

use crate::blocks;
use crate::math::{mth_floor_f32, Direction, LegacyRandom, RandomSource};

use super::config::{BlockSet, EndSpikeDef, FeatureRegistry, OreTarget};
use super::placement::{random_between_inclusive, BlockPredicate, IntProvider};
use super::providers::StateProvider;
use super::region::{FeatureRegion, Pos};

#[inline]
fn set_block_default<const N: usize>(region: &mut FeatureRegion<N>, pos: Pos, state: u16) {
    region.set_block_with_flags(pos.x, pos.y, pos.z, state, 3);
}

#[inline]
fn dir_name(d: Direction) -> &'static str {
    match d {
        Direction::Down => "down",
        Direction::Up => "up",
        Direction::North => "north",
        Direction::South => "south",
        Direction::West => "west",
        Direction::East => "east",
    }
}

// ---------------------------------------------------------------------------
// Chorus plant
// ---------------------------------------------------------------------------

fn all_neighbors_empty<const N: usize>(
    region: &FeatureRegion<N>,
    pos: Pos,
    ignore: Option<Direction>,
) -> bool {
    for d in Direction::HORIZONTAL {
        if Some(d) == ignore {
            continue;
        }
        let n = pos.relative(d);
        if !region.is_empty_block(n.x, n.y, n.z) {
            return false;
        }
    }
    true
}

fn is_chorus_plant_or_flower(state: u16) -> bool {
    matches!(blocks::block_name(state), "chorus_plant" | "chorus_flower")
}

fn chorus_plant_state_with_connections<const N: usize>(region: &FeatureRegion<N>, pos: Pos) -> u16 {
    let mut state = blocks::default_state("chorus_plant");
    let below = region.get_block(pos.x, pos.y - 1, pos.z);
    let up = region.get_block(pos.x, pos.y + 1, pos.z);
    let north = region.get_block(pos.x, pos.y, pos.z - 1);
    let east = region.get_block(pos.x + 1, pos.y, pos.z);
    let south = region.get_block(pos.x, pos.y, pos.z + 1);
    let west = region.get_block(pos.x - 1, pos.y, pos.z);
    let down_connect =
        is_chorus_plant_or_flower(below) || blocks::is_in_tag(below, "supports_chorus_plant");
    let up_connect = is_chorus_plant_or_flower(up);
    let north_connect = is_chorus_plant_or_flower(north);
    let east_connect = is_chorus_plant_or_flower(east);
    let south_connect = is_chorus_plant_or_flower(south);
    let west_connect = is_chorus_plant_or_flower(west);
    for (name, value) in [
        ("down", down_connect),
        ("up", up_connect),
        ("north", north_connect),
        ("east", east_connect),
        ("south", south_connect),
        ("west", west_connect),
    ] {
        if blocks::property(state, name).is_some() {
            state = blocks::with_property(state, name, if value { "true" } else { "false" });
        }
    }
    state
}

fn chorus_grow_tree_recursive<const N: usize>(
    region: &mut FeatureRegion<N>,
    current: Pos,
    random: &mut dyn RandomSource,
    start_pos: Pos,
    max_horizontal_spread: i32,
    depth: i32,
) {
    let mut height = random.next_int_bound(4) + 1;
    if depth == 0 {
        height += 1;
    }
    for i in 0..height {
        let target = current.offset(0, i + 1, 0);
        if !all_neighbors_empty(region, target, None) {
            return;
        }
        let st = chorus_plant_state_with_connections(region, target);
        region.set_block_with_flags(target.x, target.y, target.z, st, 2);
        let below = target.below();
        let st2 = chorus_plant_state_with_connections(region, below);
        region.set_block_with_flags(below.x, below.y, below.z, st2, 2);
    }
    let mut placed_stem = false;
    if depth < 4 {
        let mut stems = random.next_int_bound(4);
        if depth == 0 {
            stems += 1;
        }
        for _ in 0..stems {
            let direction = Direction::HORIZONTAL[random.next_int_bound(4) as usize];
            let target = current.offset(0, height, 0).relative(direction);
            if (target.x - start_pos.x).abs() < max_horizontal_spread
                && (target.z - start_pos.z).abs() < max_horizontal_spread
                && region.is_empty_block(target.x, target.y, target.z)
                && region.is_empty_block(target.x, target.y - 1, target.z)
                && all_neighbors_empty(region, target, Some(direction.opposite()))
            {
                placed_stem = true;
                let st = chorus_plant_state_with_connections(region, target);
                region.set_block_with_flags(target.x, target.y, target.z, st, 2);
                let side = target.relative(direction.opposite());
                let st2 = chorus_plant_state_with_connections(region, side);
                region.set_block_with_flags(side.x, side.y, side.z, st2, 2);
                chorus_grow_tree_recursive(
                    region,
                    target,
                    random,
                    start_pos,
                    max_horizontal_spread,
                    depth + 1,
                );
            }
        }
    }
    if !placed_stem {
        let top = current.offset(0, height, 0);
        let flower = blocks::with_property(blocks::default_state("chorus_flower"), "age", "5");
        region.set_block_with_flags(top.x, top.y, top.z, flower, 2);
    }
}

pub(crate) fn place_chorus_plant<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    if region.is_empty_block(origin.x, origin.y, origin.z) {
        let below = region.get_block(origin.x, origin.y - 1, origin.z);
        if blocks::is_in_tag(below, "supports_chorus_plant") {
            let st = chorus_plant_state_with_connections(region, origin);
            region.set_block_with_flags(origin.x, origin.y, origin.z, st, 2);
            chorus_grow_tree_recursive(region, origin, random, origin, 8, 0);
            return true;
        }
    }
    false
}

// ---------------------------------------------------------------------------
// Manhattan box iteration
// ---------------------------------------------------------------------------

fn within_box_by_manhattan_distance(
    origin: Pos,
    reach_x: i32,
    reach_y: i32,
    reach_z: i32,
) -> Vec<Pos> {
    let max_depth = reach_x + reach_y + reach_z;
    let mut out = Vec::new();
    let mut depth = 0i32;
    while depth <= max_depth {
        let max_x = reach_x.min(depth);
        let mut x = -max_x;
        while x <= max_x {
            let max_y = reach_y.min(depth - x.abs());
            let mut y = -max_y;
            while y <= max_y {
                let zz = depth - x.abs() - y.abs();
                if zz <= reach_z {
                    out.push(Pos::new(origin.x + x, origin.y + y, origin.z + zz));
                    if zz != 0 {
                        out.push(Pos::new(origin.x + x, origin.y + y, origin.z - zz));
                    }
                }
                y += 1;
            }
            x += 1;
        }
        depth += 1;
    }
    out
}

// ---------------------------------------------------------------------------
// Delta feature
// ---------------------------------------------------------------------------

fn delta_cannot_replace(state: u16) -> bool {
    matches!(
        blocks::block_name(state),
        "bedrock"
            | "nether_bricks"
            | "nether_brick_fence"
            | "nether_brick_stairs"
            | "nether_wart"
            | "chest"
            | "spawner"
    )
}

fn delta_is_clear<const N: usize>(
    region: &FeatureRegion<N>,
    pos: Pos,
    contents_state: u16,
) -> bool {
    let state = region.get_block(pos.x, pos.y, pos.z);
    if blocks::block_name_index_for_state(state)
        == blocks::block_name_index_for_state(contents_state)
    {
        return false;
    }
    if delta_cannot_replace(state) {
        return false;
    }
    for d in Direction::VALUES {
        let n = region.get_block(pos.x + d.step_x(), pos.y + d.step_y(), pos.z + d.step_z());
        let is_air = blocks::is_air(n);
        if (is_air && d != Direction::Up) || (!is_air && d == Direction::Up) {
            return false;
        }
    }
    true
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn place_delta<const N: usize>(
    contents: u16,
    rim: u16,
    size: &IntProvider,
    rim_size: &IntProvider,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    let mut any_placed = false;
    let spawn_rim = random.next_double() < 0.9;
    let (rim_x, rim_z) = if spawn_rim {
        (rim_size.sample(random), rim_size.sample(random))
    } else {
        (0, 0)
    };
    let has_rim = spawn_rim && rim_x != 0 && rim_z != 0;
    let radius_x = size.sample(random);
    let radius_z = size.sample(random);
    let radius_limit = radius_x.max(radius_z);
    for pos in within_box_by_manhattan_distance(origin, radius_x, 0, radius_z) {
        if pos.dist_manhattan(origin) > radius_limit {
            break;
        }
        if delta_is_clear(region, pos, contents) {
            if has_rim {
                any_placed = true;
                set_block_default(region, pos, rim);
            }
            let pos_offset = Pos::new(pos.x + rim_x, pos.y, pos.z + rim_z);
            if delta_is_clear(region, pos_offset, contents) {
                any_placed = true;
                set_block_default(region, pos_offset, contents);
            }
        }
    }
    any_placed
}

// ---------------------------------------------------------------------------
// Replace blobs
// ---------------------------------------------------------------------------

fn find_target<const N: usize>(
    region: &FeatureRegion<N>,
    origin: Pos,
    target_state: u16,
) -> Option<Pos> {
    let target_idx = blocks::block_name_index_for_state(target_state);
    let min_y = region.min_y;
    let max_y = region.min_y + region.height - 1;
    let mut y = origin.y.max(min_y + 1).min(max_y);
    let x = origin.x;
    let z = origin.z;
    while y > min_y + 1 {
        let state = region.get_block(x, y, z);
        if blocks::block_name_index_for_state(state) == target_idx {
            return Some(Pos::new(x, y, z));
        }
        y -= 1;
    }
    None
}

pub(crate) fn place_replace_blobs<const N: usize>(
    target_state: u16,
    replace_state: u16,
    radius: &IntProvider,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    let center = match find_target(region, origin, target_state) {
        Some(p) => p,
        None => return false,
    };
    let radius_x = radius.sample(random);
    let radius_y = radius.sample(random);
    let radius_z = radius.sample(random);
    let max_radius = radius_x.max(radius_y).max(radius_z);
    let target_idx = blocks::block_name_index_for_state(target_state);
    let mut replaced_any = false;
    for pos in within_box_by_manhattan_distance(center, radius_x, radius_y, radius_z) {
        if pos.dist_manhattan(center) > max_radius {
            break;
        }
        let state = region.get_block(pos.x, pos.y, pos.z);
        if blocks::block_name_index_for_state(state) == target_idx {
            set_block_default(region, pos, replace_state);
            replaced_any = true;
        }
    }
    replaced_any
}

// ---------------------------------------------------------------------------
// Scattered ore
// ---------------------------------------------------------------------------

fn scattered_ore_check_air_exposure<const N: usize>(
    region: &FeatureRegion<N>,
    random: &mut dyn RandomSource,
    pos: Pos,
    discard_chance: f32,
) -> bool {
    let skip = if discard_chance <= 0.0 {
        true
    } else if discard_chance >= 1.0 {
        false
    } else {
        random.next_float() >= discard_chance
    };
    if skip {
        return true;
    }
    for d in Direction::VALUES {
        let n = region.get_block(pos.x + d.step_x(), pos.y + d.step_y(), pos.z + d.step_z());
        if blocks::is_air(n) {
            return false;
        }
    }
    true
}

pub(crate) fn place_scattered_ore<const N: usize>(
    targets: &[OreTarget],
    size: i32,
    discard_chance: f32,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    let number_of_tries = random.next_int_bound(size + 1);
    for i in 0..number_of_tries {
        let max_dist = i.min(7);
        let xd = mth_round_f32((random.next_float() - random.next_float()) * max_dist as f32);
        let yd = mth_round_f32((random.next_float() - random.next_float()) * max_dist as f32);
        let zd = mth_round_f32((random.next_float() - random.next_float()) * max_dist as f32);
        let target_pos = Pos::new(origin.x + xd, origin.y + yd, origin.z + zd);
        let block_state = region.get_block(target_pos.x, target_pos.y, target_pos.z);
        for target in targets {
            if target.target.test(block_state, target_pos, random) {
                if scattered_ore_check_air_exposure(region, random, target_pos, discard_chance) {
                    region.set_block_with_flags(
                        target_pos.x,
                        target_pos.y,
                        target_pos.z,
                        target.state,
                        2,
                    );
                }
                break;
            }
        }
    }
    true
}

fn mth_round_f32(v: f32) -> i32 {
    mth_floor_f32(v + 0.5f32)
}

// ---------------------------------------------------------------------------
// Random neighbor spread
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub(crate) fn place_random_neighbor_spread<const N: usize>(
    block: &StateProvider,
    accepted_neighbors: &BlockSet,
    can_replace: &BlockPredicate,
    attempts: &IntProvider,
    xz_offset: &IntProvider,
    y_offset: &IntProvider,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    let origin_state = block.get_state(region, random, origin);
    region.set_block_with_flags(origin.x, origin.y, origin.z, origin_state, 2);
    let attempt_count = attempts.sample(random);
    for _ in 0..attempt_count {
        let dx = xz_offset.sample(random);
        let dy = y_offset.sample(random);
        let dz = xz_offset.sample(random);
        let place_pos = Pos::new(origin.x + dx, origin.y + dy, origin.z + dz);
        if can_replace.test(region, place_pos) {
            let mut neighbours = 0;
            for d in Direction::VALUES {
                let np = place_pos.relative(d);
                let ns = region.get_block(np.x, np.y, np.z);
                if accepted_neighbors.contains(ns) {
                    neighbours += 1;
                }
                if neighbours > 1 {
                    break;
                }
            }
            if neighbours == 1 {
                let state = block.get_state(region, random, place_pos);
                region.set_block_with_flags(place_pos.x, place_pos.y, place_pos.z, state, 2);
            }
        }
    }
    true
}

// ---------------------------------------------------------------------------
// Huge fungus
// ---------------------------------------------------------------------------

fn fungus_is_replaceable<const N: usize>(
    region: &FeatureRegion<N>,
    pos: Pos,
    check_non_replaceable_plants: bool,
    replaceable_blocks: &BlockPredicate,
) -> bool {
    let state = region.get_block(pos.x, pos.y, pos.z);
    if blocks::can_be_replaced(state) {
        true
    } else if check_non_replaceable_plants {
        replaceable_blocks.test(region, pos)
    } else {
        false
    }
}

fn fungus_try_place_weeping_vines<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    hat_pos: Pos,
) {
    let place_pos = hat_pos.below();
    if region.is_empty_block(place_pos.x, place_pos.y, place_pos.z) {
        let mut goal_vine_height = random_between_inclusive(random, 1, 5);
        if random.next_int_bound(7) == 0 {
            goal_vine_height *= 2;
        }
        // placeWeepingVinesColumn
        let mut p = place_pos;
        for height in 0..=goal_vine_height {
            if region.is_empty_block(p.x, p.y, p.z) {
                if height == goal_vine_height || !region.is_empty_block(p.x, p.y - 1, p.z) {
                    let age = random_between_inclusive(random, 23, 25);
                    let mut state = blocks::default_state("weeping_vines");
                    if blocks::property(state, "age").is_some() {
                        state = blocks::with_property(state, "age", &age.to_string());
                    }
                    region.set_block_with_flags(p.x, p.y, p.z, state, 2);
                    break;
                }
                let state = blocks::default_state("weeping_vines_plant");
                region.set_block_with_flags(p.x, p.y, p.z, state, 2);
            }
            p.y -= 1;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn fungus_place_hat_block<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    pos: Pos,
    decor_prob: f32,
    hat_prob: f32,
    vines_prob: f32,
    hat_state: u16,
    decor_state: u16,
) {
    if random.next_float() < decor_prob {
        set_block_default(region, pos, decor_state);
    } else if random.next_float() < hat_prob {
        set_block_default(region, pos, hat_state);
        if random.next_float() < vines_prob {
            fungus_try_place_weeping_vines(region, random, pos);
        }
    }
}

fn fungus_place_hat_drop_block<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    pos: Pos,
    place_vines: bool,
    hat_state: u16,
    decor_state: u16,
) {
    let below = region.get_block(pos.x, pos.y - 1, pos.z);
    if blocks::block_name_index_for_state(below) == blocks::block_name_index_for_state(hat_state) {
        set_block_default(region, pos, hat_state);
    } else if random.next_float() < 0.15 {
        set_block_default(region, pos, hat_state);
        if place_vines && random.next_int_bound(11) == 0 {
            fungus_try_place_weeping_vines(region, random, pos);
        }
        let _ = decor_state;
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn place_huge_fungus<const N: usize>(
    valid_base: u16,
    stem_state: u16,
    hat_state: u16,
    decor_state: u16,
    replaceable_blocks: &BlockPredicate,
    planted: bool,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    let below_state = region.get_block(origin.x, origin.y - 1, origin.z);
    if blocks::block_name_index_for_state(below_state)
        != blocks::block_name_index_for_state(valid_base)
    {
        return false;
    }
    let mut total_height = random_between_inclusive(random, 4, 13);
    if random.next_int_bound(12) == 0 {
        total_height *= 2;
    }
    if !planted {
        let max_height = region.anchor_height;
        if origin.y + total_height + 1 >= max_height {
            return false;
        }
    }
    let is_huge = !planted && random.next_float() < 0.06f32;
    // level.setBlock(origin, AIR, 260)
    region.set_block_with_flags(origin.x, origin.y, origin.z, 0, 260);
    // placeStem
    let stem_radius: i32 = if is_huge { 1 } else { 0 };
    for dx in -stem_radius..=stem_radius {
        for dz in -stem_radius..=stem_radius {
            let corner = is_huge && dx.abs() == stem_radius && dz.abs() == stem_radius;
            for dy in 0..total_height {
                let p = Pos::new(origin.x + dx, origin.y + dy, origin.z + dz);
                if fungus_is_replaceable(region, p, true, replaceable_blocks) {
                    if planted {
                        if !region.is_empty_block(p.x, p.y - 1, p.z) {
                            set_block_default(region, p, 0);
                        }
                        set_block_default(region, p, stem_state);
                    } else if corner {
                        if random.next_float() < 0.1f32 {
                            set_block_default(region, p, stem_state);
                        }
                    } else {
                        set_block_default(region, p, stem_state);
                    }
                }
            }
        }
    }
    // placeHat
    let place_vines = blocks::block_name_index_for_state(hat_state)
        == blocks::block_name_index_for_state(blocks::default_state("nether_wart_block"));
    let hat_height = (random.next_int_bound(1 + total_height / 3) + 5).min(total_height);
    let hat_start_y = total_height - hat_height;
    for dy in hat_start_y..=total_height {
        let mut radius = if dy < total_height - random.next_int_bound(3) {
            2
        } else {
            1
        };
        if hat_height > 8 && dy < hat_start_y + 4 {
            radius = 3;
        }
        if is_huge {
            radius += 1;
        }
        for dx in -radius..=radius {
            for dz in -radius..=radius {
                let is_edge_x = dx == -radius || dx == radius;
                let is_edge_z = dz == -radius || dz == radius;
                let inside = !is_edge_x && !is_edge_z && dy != total_height;
                let corner = is_edge_x && is_edge_z;
                let is_hat_bottom = dy < hat_start_y + 3;
                let p = Pos::new(origin.x + dx, origin.y + dy, origin.z + dz);
                if fungus_is_replaceable(region, p, false, replaceable_blocks) {
                    if planted && !region.is_empty_block(p.x, p.y - 1, p.z) {
                        set_block_default(region, p, 0);
                    }
                    if is_hat_bottom {
                        if !inside {
                            fungus_place_hat_drop_block(
                                region,
                                random,
                                p,
                                place_vines,
                                hat_state,
                                decor_state,
                            );
                        }
                    } else if inside {
                        fungus_place_hat_block(
                            region,
                            random,
                            p,
                            0.1f32,
                            0.2f32,
                            if place_vines { 0.1f32 } else { 0.0 },
                            hat_state,
                            decor_state,
                        );
                    } else if corner {
                        fungus_place_hat_block(
                            region,
                            random,
                            p,
                            0.01f32,
                            0.7f32,
                            if place_vines { 0.083f32 } else { 0.0 },
                            hat_state,
                            decor_state,
                        );
                    } else {
                        fungus_place_hat_block(
                            region,
                            random,
                            p,
                            5.0e-4f32,
                            0.98f32,
                            if place_vines { 0.07f32 } else { 0.0 },
                            hat_state,
                            decor_state,
                        );
                    }
                }
            }
        }
    }
    true
}

// ---------------------------------------------------------------------------
// End features
// ---------------------------------------------------------------------------

pub(crate) fn place_end_island<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    let mut size = random.next_int_bound(3) as f32 + 4.0f32;
    let end_stone = blocks::default_state("end_stone");
    let mut y = 0i32;
    while size > 0.5f32 {
        let min_x = libm::floorf(-size) as i32;
        let max_x = libm::ceilf(size) as i32;
        let min_z = libm::floorf(-size) as i32;
        let max_z = libm::ceilf(size) as i32;
        for x in min_x..=max_x {
            for z in min_z..=max_z {
                let left = (x * x + z * z) as f32;
                let right = (size + 1.0f32) * (size + 1.0f32);
                if left <= right {
                    set_block_default(
                        region,
                        Pos::new(origin.x + x, origin.y + y, origin.z + z),
                        end_stone,
                    );
                }
            }
        }
        size -= random.next_int_bound(2) as f32 + 0.5f32;
        y -= 1;
    }
    true
}

pub(crate) fn place_end_platform<const N: usize>(
    region: &mut FeatureRegion<N>,
    origin: Pos,
) -> bool {
    let obsidian = blocks::default_state("obsidian");
    for dz in -2..=2 {
        for dx in -2..=2 {
            for dy in -1..3 {
                let p = Pos::new(origin.x + dx, origin.y + dy, origin.z + dz);
                let desired = if dy == -1 { obsidian } else { 0 };
                let current = region.get_block(p.x, p.y, p.z);
                if blocks::block_name_index_for_state(current)
                    != blocks::block_name_index_for_state(desired)
                {
                    set_block_default(region, p, desired);
                }
            }
        }
    }
    true
}

fn end_podium_set_if_changed<const N: usize>(region: &mut FeatureRegion<N>, pos: Pos, state: u16) {
    let current = region.get_block(pos.x, pos.y, pos.z);
    if blocks::block_name_index_for_state(current) != blocks::block_name_index_for_state(state) {
        set_block_default(region, pos, state);
    }
}

pub(crate) fn place_end_podium<const N: usize>(
    active: bool,
    region: &mut FeatureRegion<N>,
    origin: Pos,
) -> bool {
    let bedrock = blocks::default_state("bedrock");
    let end_stone = blocks::default_state("end_stone");
    let end_portal = blocks::default_state("end_portal");
    let min_x = origin.x - 4;
    let max_x = origin.x + 4;
    let min_y = origin.y - 1;
    let max_y = origin.y + 32;
    let min_z = origin.z - 4;
    let max_z = origin.z + 4;
    for z in min_z..=max_z {
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                let pos = Pos::new(x, y, z);
                let dx = x - origin.x;
                let dy = y - origin.y;
                let dz = z - origin.z;
                let dist_sqr = (dx * dx + dy * dy + dz * dz) as f64;
                let inside_rim = dist_sqr < 2.5 * 2.5;
                if inside_rim || dist_sqr < 3.5 * 3.5 {
                    if pos.y < origin.y {
                        if inside_rim {
                            end_podium_set_if_changed(region, pos, bedrock);
                        } else {
                            end_podium_set_if_changed(region, pos, end_stone);
                        }
                    } else if pos.y > origin.y {
                        end_podium_set_if_changed(region, pos, 0);
                    } else if !inside_rim {
                        end_podium_set_if_changed(region, pos, bedrock);
                    } else if active {
                        end_podium_set_if_changed(region, pos, end_portal);
                    } else {
                        end_podium_set_if_changed(region, pos, 0);
                    }
                }
            }
        }
    }
    for y in 0..4 {
        let p = Pos::new(origin.x, origin.y + y, origin.z);
        end_podium_set_if_changed(region, p, bedrock);
    }
    let center = Pos::new(origin.x, origin.y + 2, origin.z);
    for face in Direction::HORIZONTAL {
        let mut state = blocks::default_state("wall_torch");
        if blocks::property(state, "facing").is_some() {
            state = blocks::with_property(state, "facing", dir_name(face));
        }
        end_podium_set_if_changed(region, center.relative(face), state);
    }
    true
}

pub(crate) fn place_end_gateway<const N: usize>(
    region: &mut FeatureRegion<N>,
    origin: Pos,
    exit: Option<[i32; 3]>,
    exact: bool,
) -> bool {
    let _ = (exit, exact);
    let bedrock = blocks::default_state("bedrock");
    let end_gateway = blocks::default_state("end_gateway");
    for z in origin.z - 1..=origin.z + 1 {
        for y in origin.y - 2..=origin.y + 2 {
            for x in origin.x - 1..=origin.x + 1 {
                let same_x = x == origin.x;
                let same_y = y == origin.y;
                let same_z = z == origin.z;
                let end = (y - origin.y).abs() == 2;
                let state = if same_x && same_y && same_z {
                    end_gateway
                } else if same_y {
                    0
                } else if (same_x || same_z) && (!end || (same_x && same_z)) {
                    bedrock
                } else {
                    0
                };
                set_block_default(region, Pos::new(x, y, z), state);
            }
        }
    }
    true
}

fn end_spikes_for_seed(seed: i64) -> Vec<EndSpikeDef> {
    let mut r = LegacyRandom::new(seed);
    let key = r.next_long() & 65535;
    let mut sizes: Vec<i32> = (0..10).collect();
    let mut shuffle_random = LegacyRandom::new(key);
    let mut i = 10i32;
    while i > 1 {
        let swap_to = shuffle_random.next_int_bound(i);
        sizes.swap((i - 1) as usize, swap_to as usize);
        i -= 1;
    }
    let mut out = Vec::with_capacity(10);
    for (idx, size) in sizes.into_iter().enumerate() {
        let i = idx as f64;
        let x = crate::math::floor_f64(
            42.0 * libm::cos(2.0 * (-core::f64::consts::PI + (core::f64::consts::PI / 10.0) * i)),
        ) as i32;
        let z = crate::math::floor_f64(
            42.0 * libm::sin(2.0 * (-core::f64::consts::PI + (core::f64::consts::PI / 10.0) * i)),
        ) as i32;
        out.push(EndSpikeDef {
            center_x: x,
            center_z: z,
            radius: 2 + size / 3,
            height: 76 + size * 3,
            guarded: size == 1 || size == 2,
        });
    }
    out
}

fn place_end_spike_one<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    spike: &EndSpikeDef,
    crystal_invulnerable: bool,
    crystal_beam_target: Option<[i32; 3]>,
) {
    let _ = (crystal_invulnerable, crystal_beam_target);
    let obsidian = blocks::default_state("obsidian");
    let radius = spike.radius;
    for z in spike.center_z - radius..=spike.center_z + radius {
        for y in region.min_y..=spike.height + 10 {
            for x in spike.center_x - radius..=spike.center_x + radius {
                let dx = (x - spike.center_x) as f64;
                let dz = (z - spike.center_z) as f64;
                let dist_sqr = dx * dx + dz * dz;
                if dist_sqr <= (radius * radius + 1) as f64 && y < spike.height {
                    set_block_default(region, Pos::new(x, y, z), obsidian);
                } else if y > 65 {
                    set_block_default(region, Pos::new(x, y, z), 0);
                }
            }
        }
    }
    if spike.guarded {
        let iron_bars = blocks::default_state("iron_bars");
        for dx in -2i32..=2 {
            for dz in -2i32..=2 {
                for dy in 0..=3 {
                    let is_x_side = dx.abs() == 2;
                    let is_z_side = dz.abs() == 2;
                    let top = dy == 3;
                    if is_x_side || is_z_side || top {
                        let x_edge = dx == -2 || dx == 2 || top;
                        let z_edge = dz == -2 || dz == 2 || top;
                        let mut state = iron_bars;
                        for (name, val) in [
                            ("north", x_edge && dz != -2),
                            ("south", x_edge && dz != 2),
                            ("west", z_edge && dx != -2),
                            ("east", z_edge && dx != 2),
                        ] {
                            if blocks::property(state, name).is_some() {
                                state = blocks::with_property(
                                    state,
                                    name,
                                    if val { "true" } else { "false" },
                                );
                            }
                        }
                        set_block_default(
                            region,
                            Pos::new(spike.center_x + dx, spike.height + dy, spike.center_z + dz),
                            state,
                        );
                    }
                }
            }
        }
    }
    let _ = random.next_float();
    let crystal_pos = Pos::new(spike.center_x, spike.height + 1, spike.center_z);
    let below = crystal_pos.below();
    set_block_default(region, below, blocks::default_state("bedrock"));
    set_block_default(region, crystal_pos, blocks::default_state("fire"));
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn place_end_spike<const N: usize>(
    spikes: &[EndSpikeDef],
    crystal_invulnerable: bool,
    crystal_beam_target: Option<[i32; 3]>,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    let computed;
    let list: &[EndSpikeDef] = if spikes.is_empty() {
        computed = end_spikes_for_seed(region.seed);
        &computed
    } else {
        spikes
    };
    let chunk_x = origin.x >> 4;
    let chunk_z = origin.z >> 4;
    for spike in list {
        if (spike.center_x >> 4) == chunk_x && (spike.center_z >> 4) == chunk_z {
            place_end_spike_one(
                region,
                random,
                spike,
                crystal_invulnerable,
                crystal_beam_target,
            );
        }
    }
    true
}

// ---------------------------------------------------------------------------
// Basalt pillars / columns
// ---------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub(crate) fn place_single_block_pillar<const N: usize>(
    block: &StateProvider,
    can_replace: &BlockPredicate,
    direction: Direction,
    chance_to_continue: f32,
    cap_feature: Option<&alloc::rc::Rc<super::config::PlacedFeature>>,
    registry: &FeatureRegistry,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
    simplex: &crate::noise::SimplexNoise,
) -> bool {
    let mut pos = origin;
    while can_replace.test(region, pos)
        && random.next_float() < chance_to_continue
        && region.is_inside_build_height(pos.y)
    {
        let state = block.get_state(region, random, pos);
        region.set_block_with_flags(pos.x, pos.y, pos.z, state, 2);
        pos = pos.relative(direction);
    }
    pos = pos.relative(direction.opposite());
    if let Some(cap) = cap_feature {
        let _ = super::features::place_placed_feature(
            cap, registry, region, random, pos, None, simplex,
        );
    }
    true
}

pub(crate) fn place_projected_random_patchy_square<const N: usize>(
    block: &StateProvider,
    project_through: &BlockPredicate,
    size: &IntProvider,
    max_projection_height: i32,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    pos: Pos,
) -> bool {
    let size_val = size.sample(random);
    let bound = size_val * size_val + 1;
    for dx in -size_val..=size_val {
        for dz in -size_val..=size_val {
            let probability = dx.abs() * dz.abs();
            if random.next_int_bound(bound) < bound - probability {
                let mut base = Pos::new(pos.x + dx, pos.y, pos.z + dz);
                let mut drop = max_projection_height;
                loop {
                    let below = base.below();
                    if !project_through.test(region, below) {
                        break;
                    }
                    base = below;
                    drop -= 1;
                    if drop <= 0 {
                        break;
                    }
                }
                if let Some(state) = block.get_optional_state(region, random, base) {
                    region.set_block_with_flags(base.x, base.y, base.z, state, 2);
                }
            }
        }
    }
    true
}

fn column_can_place_at<const N: usize>(
    region: &FeatureRegion<N>,
    pos: Pos,
    can_replace: &BlockPredicate,
    cannot_place_on: &BlockSet,
) -> bool {
    if !can_replace.test(region, pos) {
        return false;
    }
    let below = region.get_block(pos.x, pos.y - 1, pos.z);
    !blocks::is_air(below) && !cannot_place_on.contains(below)
}

fn column_find_surface<const N: usize>(
    region: &FeatureRegion<N>,
    mut cursor: Pos,
    mut limit: i32,
    can_replace: &BlockPredicate,
    cannot_place_on: &BlockSet,
) -> Option<Pos> {
    while cursor.y > region.min_y + 1 && limit > 0 {
        limit -= 1;
        if column_can_place_at(region, cursor, can_replace, cannot_place_on) {
            return Some(cursor);
        }
        cursor.y -= 1;
    }
    None
}

fn column_find_air<const N: usize>(
    region: &FeatureRegion<N>,
    mut cursor: Pos,
    mut limit: i32,
    cannot_place_on: &BlockSet,
) -> Option<Pos> {
    let max_y = region.min_y + region.height - 1;
    while cursor.y <= max_y && limit > 0 {
        limit -= 1;
        let state = region.get_block(cursor.x, cursor.y, cursor.z);
        if cannot_place_on.contains(state) {
            return None;
        }
        if blocks::is_air(state) {
            return Some(cursor);
        }
        cursor.y += 1;
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn column_place_column<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
    column_height: i32,
    reach: i32,
    block: &StateProvider,
    continue_through: &BlockPredicate,
    can_replace: &BlockPredicate,
    cannot_place_on: &BlockSet,
) -> bool {
    let mut placed_any = false;
    for z in origin.z - reach..=origin.z + reach {
        for x in origin.x - reach..=origin.x + reach {
            let pos = Pos::new(x, origin.y, z);
            let step_limit = pos.dist_manhattan(origin);
            let column_pos = if can_replace.test(region, pos) {
                column_find_surface(region, pos, step_limit, can_replace, cannot_place_on)
            } else {
                column_find_air(region, pos, step_limit, cannot_place_on)
            };
            if let Some(cp) = column_pos {
                let mut blocks_y = column_height - step_limit / 2;
                let mut cursor = cp;
                while blocks_y >= 0 {
                    if can_replace.test(region, cursor) {
                        let state = block.get_state(region, random, cursor);
                        region.set_block_with_flags(cursor.x, cursor.y, cursor.z, state, 3);
                        cursor.y += 1;
                        placed_any = true;
                    } else {
                        if !continue_through.test(region, cursor) {
                            break;
                        }
                        cursor.y += 1;
                    }
                    blocks_y -= 1;
                }
            }
        }
    }
    placed_any
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn place_stepped_column_cluster<const N: usize>(
    block: &StateProvider,
    continue_through: &BlockPredicate,
    can_replace: &BlockPredicate,
    cannot_place_on: &BlockSet,
    cluster_reach: &IntProvider,
    column_count: &IntProvider,
    column_reach: &IntProvider,
    height: &IntProvider,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    if !column_can_place_at(region, origin, can_replace, cannot_place_on) {
        return false;
    }
    let column_height = height.sample(random);
    let cluster_reach_val = column_height.min(cluster_reach.sample(random));
    let count = column_count.sample(random);
    let mut placed = false;
    let min_x = origin.x - cluster_reach_val;
    let max_x = origin.x + cluster_reach_val;
    let width = max_x - min_x + 1;
    let min_z = origin.z - cluster_reach_val;
    let max_z = origin.z + cluster_reach_val;
    let depth = max_z - min_z + 1;
    for _ in 0..count {
        let px = min_x + random.next_int_bound(width);
        let _py = origin.y + random.next_int_bound(1);
        let pz = min_z + random.next_int_bound(depth);
        let pos = Pos::new(px, origin.y, pz);
        let blocks_to_place_y = column_height - pos.dist_manhattan(origin);
        if blocks_to_place_y >= 0 {
            let reach = column_reach.sample(random);
            placed |= column_place_column(
                region,
                random,
                pos,
                blocks_to_place_y,
                reach,
                block,
                continue_through,
                can_replace,
                cannot_place_on,
            );
        }
    }
    placed
}
