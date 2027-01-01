//! Feature algorithms and placement execution.

use alloc::vec;
use alloc::vec::Vec;

use crate::blocks;
use crate::math::{mth_floor_f64, mth_sin, Direction, RandomSource};
use crate::noise::SimplexNoise;

use super::config::{BlockSet, FeatureConfig, FeatureRegistry, PlacedFeature, SpringFluid};
use super::providers::StateProvider;
use super::region::{FeatureRegion, HeightmapType, Pos};
use super::tree::{self, JavaPosSet, TreeDecorator};

pub(crate) fn place_placed_feature<const N: usize>(
    pf: &PlacedFeature,
    registry: &FeatureRegistry,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
    top_feature: Option<usize>,
    simplex: &SimplexNoise,
) -> bool {
    if pf.placement.is_empty() {
        return place_feature_config(&pf.feature, registry, region, random, origin, simplex);
    }
    let mut positions = vec![origin];
    let mut indices = vec![0usize];
    let mut placed_any = false;
    while let Some(pos) = positions.pop() {
        let modifier_index = indices.pop().unwrap();
        let mut modified = Vec::new();
        let mut noise_source = |x: f64, z: f64| simplex.get_2d(x, z) as f64;
        pf.placement[modifier_index].modify(
            region,
            top_feature,
            random,
            pos,
            &mut modified,
            &mut noise_source,
        );
        let next = modifier_index + 1;
        if next < pf.placement.len() {
            for p in modified.into_iter().rev() {
                positions.push(p);
                indices.push(next);
            }
        } else {
            for p in modified {
                placed_any |=
                    place_feature_config(&pf.feature, registry, region, random, p, simplex);
            }
        }
    }
    placed_any
}

fn place_feature_config<const N: usize>(
    cfg: &FeatureConfig,
    registry: &FeatureRegistry,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
    simplex: &SimplexNoise,
) -> bool {
    match cfg {
        FeatureConfig::NoOp => false,
        FeatureConfig::SimpleBlock { to_place, .. } => {
            place_simple_block(to_place, region, random, origin)
        }
        FeatureConfig::BlockPile { state_provider } => {
            place_block_pile(state_provider, region, random, origin)
        }
        FeatureConfig::Ore {
            targets,
            size,
            discard_chance,
        } => place_ore(targets, *size, *discard_chance, region, random, origin),
        FeatureConfig::RandomSelector { features, default } => {
            for (chance, pf) in features {
                if random.next_float() < *chance {
                    return place_placed_feature(
                        pf, registry, region, random, origin, None, simplex,
                    );
                }
            }
            place_placed_feature(default, registry, region, random, origin, None, simplex)
        }
        FeatureConfig::RandomBooleanSelector {
            feature_true,
            feature_false,
        } => {
            let result = random.next_bool();
            if result {
                place_placed_feature(
                    feature_true,
                    registry,
                    region,
                    random,
                    origin,
                    None,
                    simplex,
                )
            } else {
                place_placed_feature(
                    feature_false,
                    registry,
                    region,
                    random,
                    origin,
                    None,
                    simplex,
                )
            }
        }
        FeatureConfig::SimpleRandomSelector { features } => {
            if features.is_empty() {
                return false;
            }
            let idx = random.next_int_bound(features.len() as i32) as usize;
            place_placed_feature(
                &features[idx],
                registry,
                region,
                random,
                origin,
                None,
                simplex,
            )
        }
        FeatureConfig::WeightedRandomSelector { features } => {
            let total: i32 = features.iter().map(|(w, _)| *w).sum();
            if total <= 0 {
                return false;
            }
            let mut pick = random.next_int_bound(total);
            for (w, pf) in features {
                pick -= *w;
                if pick < 0 {
                    return place_placed_feature(
                        pf, registry, region, random, origin, None, simplex,
                    );
                }
            }
            false
        }
        FeatureConfig::Sequence { features } => {
            for pf in features {
                if !place_placed_feature(pf, registry, region, random, origin, None, simplex) {
                    return false;
                }
            }
            true
        }
        FeatureConfig::Overlay { features } => {
            let mut placed_any = false;
            for pf in features {
                placed_any |=
                    place_placed_feature(pf, registry, region, random, origin, None, simplex);
            }
            placed_any
        }
        FeatureConfig::BlockColumn {
            layers,
            direction,
            allowed_placement,
            prioritize_tip,
        } => place_block_column(
            layers,
            *direction,
            allowed_placement,
            *prioritize_tip,
            region,
            random,
            origin,
        ),
        FeatureConfig::Disk {
            state_provider,
            target,
            radius,
            half_height,
        } => place_disk(
            state_provider,
            target,
            radius,
            *half_height,
            region,
            random,
            origin,
        ),
        FeatureConfig::Spring {
            state,
            requires_block_below,
            rock_count,
            hole_count,
            valid_blocks,
        } => place_spring(
            *state,
            *requires_block_below,
            *rock_count,
            *hole_count,
            valid_blocks,
            region,
            origin,
        ),
        FeatureConfig::BlockBlob {
            state,
            can_place_on,
        } => place_block_blob(*state, can_place_on, region, random, origin),
        FeatureConfig::BlueIce => place_blue_ice(region, random, origin),
        FeatureConfig::Bamboo { probability } => place_bamboo(*probability, region, random, origin),
        FeatureConfig::Spike {
            state,
            can_place_on,
            can_replace,
        } => place_spike(*state, can_place_on, can_replace, region, random, origin),
        FeatureConfig::Lake {
            fluid,
            barrier,
            can_place_feature,
            can_replace_with_air_or_fluid,
            can_replace_with_barrier,
        } => place_lake(
            fluid,
            barrier,
            can_place_feature,
            can_replace_with_air_or_fluid,
            can_replace_with_barrier,
            region,
            random,
            origin,
            registry,
        ),
        FeatureConfig::HugeBrownMushroom {
            cap_provider,
            stem_provider,
            foliage_radius,
            can_place_on,
        } => place_huge_mushroom(
            false,
            cap_provider,
            stem_provider,
            *foliage_radius,
            can_place_on,
            region,
            random,
            origin,
        ),
        FeatureConfig::HugeRedMushroom {
            cap_provider,
            stem_provider,
            foliage_radius,
            can_place_on,
        } => place_huge_mushroom(
            true,
            cap_provider,
            stem_provider,
            *foliage_radius,
            can_place_on,
            region,
            random,
            origin,
        ),
        FeatureConfig::Tree(tree_cfg) => {
            let mut pale_cb =
                |r: &mut FeatureRegion<N>, rng: &mut dyn RandomSource, p: Pos| -> bool {
                    match registry.pale_moss_patch() {
                        Some(cfg) => place_feature_config(cfg, registry, r, rng, p, simplex),
                        None => false,
                    }
                };
            tree_cfg.place(region, random, origin, &mut pale_cb)
        }
        FeatureConfig::FallenTree {
            trunk_provider,
            log_length,
            stump_decorators,
            log_decorators,
        } => place_fallen_tree(
            trunk_provider,
            log_length,
            stump_decorators,
            log_decorators,
            region,
            random,
            origin,
            registry,
            simplex,
        ),
        FeatureConfig::RootSystem {
            tree_feature,
            required_vertical_space_for_tree,
            level_test_distance,
            max_level_deviation,
            root_radius,
            root_replaceable,
            root_state_provider,
            root_placement_attempts,
            root_column_max_height,
            hanging_root_radius,
            hanging_roots_vertical_span,
            hanging_root_state_provider,
            hanging_root_placement_attempts,
            allowed_vertical_water_for_tree,
            allowed_tree_position,
        } => place_root_system(
            tree_feature,
            *required_vertical_space_for_tree,
            *level_test_distance,
            *max_level_deviation,
            *root_radius,
            root_replaceable,
            root_state_provider,
            *root_placement_attempts,
            *root_column_max_height,
            *hanging_root_radius,
            *hanging_roots_vertical_span,
            hanging_root_state_provider,
            *hanging_root_placement_attempts,
            *allowed_vertical_water_for_tree,
            allowed_tree_position,
            registry,
            region,
            random,
            origin,
            simplex,
        ),
        FeatureConfig::MultifaceGrowth {
            block_name,
            can_be_placed_on,
            can_place_on_floor,
            can_place_on_ceiling,
            can_place_on_wall,
            search_range,
            chance_of_spreading,
        } => place_multiface_growth(
            block_name,
            can_be_placed_on,
            *can_place_on_floor,
            *can_place_on_ceiling,
            *can_place_on_wall,
            *search_range,
            *chance_of_spreading,
            region,
            random,
            origin,
        ),
        FeatureConfig::Vines => place_vines(region, origin),
        FeatureConfig::UnderwaterMagma {
            floor_search_range,
            placement_radius_around_floor,
            placement_probability_per_valid_position,
        } => place_underwater_magma(
            *floor_search_range,
            *placement_radius_around_floor,
            *placement_probability_per_valid_position,
            region,
            random,
            origin,
        ),
        FeatureConfig::FreezeTopLayer => place_freeze_top_layer(region, origin, registry),
        FeatureConfig::FillLayer { height, state } => {
            place_fill_layer(region, origin, *height, *state)
        }
        FeatureConfig::VoidStartPlatform => place_void_start_platform(region, origin),
        FeatureConfig::MonsterRoom => super::extra::place_monster_room(region, random, origin),
        FeatureConfig::Template {
            templates,
            processors,
        } => super::extra::place_template_feature(templates, processors, region, random, origin),
        FeatureConfig::VegetationPatch {
            replaceable,
            ground_state,
            vegetation_feature,
            surface,
            depth,
            extra_bottom_block_chance,
            vertical_range,
            vegetation_chance,
            xz_radius,
            extra_edge_column_chance,
            waterlogged,
        } => super::extra::place_vegetation_patch(
            replaceable,
            ground_state,
            vegetation_feature,
            *surface,
            depth,
            *extra_bottom_block_chance,
            *vertical_range,
            *vegetation_chance,
            xz_radius,
            *extra_edge_column_chance,
            *waterlogged,
            registry,
            region,
            random,
            origin,
            simplex,
        ),
        FeatureConfig::Speleothem {
            base_block,
            pointed_block,
            replaceable_blocks,
            chance_of_taller_generation,
            chance_of_directional_spread,
            chance_of_spread_radius2,
            chance_of_spread_radius3,
        } => super::extra::place_speleothem(
            *base_block,
            *pointed_block,
            replaceable_blocks,
            *chance_of_taller_generation,
            *chance_of_directional_spread,
            *chance_of_spread_radius2,
            *chance_of_spread_radius3,
            region,
            random,
            origin,
        ),
        FeatureConfig::SpeleothemCluster {
            base_block,
            pointed_block,
            replaceable_blocks,
            floor_to_ceiling_search_range,
            height,
            radius,
            max_stalagmite_stalactite_height_diff,
            height_deviation,
            speleothem_block_layer_thickness,
            density,
            wetness,
            chance_of_speleothem_at_max_distance_from_center,
            max_distance_from_edge_affecting_chance_of_speleothem,
            max_distance_from_center_affecting_height_bias,
            placement_mode,
            set_attached_base,
            allow_water_placement,
        } => super::extra::place_speleothem_cluster(
            *base_block,
            *pointed_block,
            replaceable_blocks,
            *floor_to_ceiling_search_range,
            height,
            radius,
            *max_stalagmite_stalactite_height_diff,
            *height_deviation,
            speleothem_block_layer_thickness,
            density,
            wetness,
            *chance_of_speleothem_at_max_distance_from_center,
            *max_distance_from_edge_affecting_chance_of_speleothem,
            *max_distance_from_center_affecting_height_bias,
            *placement_mode,
            *set_attached_base,
            *allow_water_placement,
            region,
            random,
            origin,
        ),
        FeatureConfig::LargeSpeleothem {
            base_block,
            replaceable_blocks,
            floor_to_ceiling_search_range,
            column_radius,
            height_scale,
            max_column_radius_to_cave_height_ratio,
            stalactite_bluntness,
            stalagmite_bluntness,
            wind_speed,
            min_radius_for_wind,
            min_bluntness_for_wind,
        } => super::extra::place_large_speleothem(
            *base_block,
            replaceable_blocks,
            *floor_to_ceiling_search_range,
            column_radius,
            height_scale,
            *max_column_radius_to_cave_height_ratio,
            stalactite_bluntness,
            stalagmite_bluntness,
            wind_speed,
            *min_radius_for_wind,
            *min_bluntness_for_wind,
            region,
            random,
            origin,
        ),
        FeatureConfig::CoralTree { feature } => {
            super::extra::place_coral_tree(feature, registry, region, random, origin, simplex)
        }
        FeatureConfig::CoralClaw { feature } => {
            super::extra::place_coral_claw(feature, registry, region, random, origin, simplex)
        }
        FeatureConfig::Iceberg { state } => {
            super::extra::place_iceberg(*state, region, random, origin)
        }
        FeatureConfig::Fossil {
            fossil_structures,
            overlay_structures,
            fossil_processors,
            overlay_processors,
            max_empty_corners_allowed,
        } => super::extra::place_fossil(
            fossil_structures,
            overlay_structures,
            fossil_processors,
            overlay_processors,
            *max_empty_corners_allowed,
            region,
            random,
            origin,
        ),
        FeatureConfig::Crevasse {
            max_width,
            max_length,
            min_footprint,
            cursor_surface_search_range,
            column_surface_search_range,
            twistiness,
            tapering,
            turn_factor,
            carve_depth,
            fill_depth,
            surface_block,
            fill_block,
            carvable_blocks,
            acceptable_barrier,
        } => super::extra::place_crevasse(
            *max_width,
            *max_length,
            *min_footprint,
            *cursor_surface_search_range,
            *column_surface_search_range,
            *twistiness,
            *tapering,
            *turn_factor,
            carve_depth,
            fill_depth,
            surface_block,
            fill_block,
            carvable_blocks,
            acceptable_barrier,
            region,
            random,
            origin,
        ),
        FeatureConfig::Geode {
            blocks,
            layers,
            crack,
            use_potential_placements_chance,
            use_alternate_layer0_chance,
            placements_require_layer0_alternate,
            outer_wall_distance,
            distribution_points,
            point_offset,
            min_gen_offset,
            max_gen_offset,
            noise_multiplier,
            invalid_blocks_threshold,
        } => super::extra::place_geode(
            blocks,
            layers,
            crack,
            *use_potential_placements_chance,
            *use_alternate_layer0_chance,
            *placements_require_layer0_alternate,
            outer_wall_distance,
            distribution_points,
            point_offset,
            *min_gen_offset,
            *max_gen_offset,
            *noise_multiplier,
            *invalid_blocks_threshold,
            region,
            random,
            origin,
        ),
        FeatureConfig::SculkPatch {
            charge_count,
            amount_per_charge,
            spread_attempts,
            growth_rounds,
            spread_rounds,
        } => super::extra::place_sculk_patch(
            *charge_count,
            *amount_per_charge,
            *spread_attempts,
            *growth_rounds,
            *spread_rounds,
            region,
            random,
            origin,
        ),
        FeatureConfig::ChorusPlant => super::nether_end::place_chorus_plant(region, random, origin),
        FeatureConfig::Delta {
            contents,
            rim,
            size,
            rim_size,
        } => {
            super::nether_end::place_delta(*contents, *rim, size, rim_size, region, random, origin)
        }
        FeatureConfig::EndGateway { exit, exact } => {
            super::nether_end::place_end_gateway(region, origin, *exit, *exact)
        }
        FeatureConfig::EndIsland => super::nether_end::place_end_island(region, random, origin),
        FeatureConfig::EndPlatform => super::nether_end::place_end_platform(region, origin),
        FeatureConfig::EndPodium { active } => {
            super::nether_end::place_end_podium(*active, region, origin)
        }
        FeatureConfig::EndSpike {
            spikes,
            crystal_invulnerable,
            crystal_beam_target,
        } => super::nether_end::place_end_spike(
            spikes,
            *crystal_invulnerable,
            *crystal_beam_target,
            region,
            random,
            origin,
        ),
        FeatureConfig::HugeFungus {
            valid_base,
            stem_state,
            hat_state,
            decor_state,
            replaceable_blocks,
            planted,
        } => super::nether_end::place_huge_fungus(
            *valid_base,
            *stem_state,
            *hat_state,
            *decor_state,
            replaceable_blocks,
            *planted,
            region,
            random,
            origin,
        ),
        FeatureConfig::ReplaceBlobs {
            target,
            state,
            radius,
        } => {
            super::nether_end::place_replace_blobs(*target, *state, radius, region, random, origin)
        }
        FeatureConfig::RandomNeighborSpread {
            block,
            accepted_neighbors,
            can_replace,
            attempts,
            xz_offset,
            y_offset,
        } => super::nether_end::place_random_neighbor_spread(
            block,
            accepted_neighbors,
            can_replace,
            attempts,
            xz_offset,
            y_offset,
            region,
            random,
            origin,
        ),
        FeatureConfig::ScatteredOre {
            targets,
            size,
            discard_chance,
        } => super::nether_end::place_scattered_ore(
            targets,
            *size,
            *discard_chance,
            region,
            random,
            origin,
        ),
        FeatureConfig::SingleBlockPillar {
            block,
            can_replace,
            direction,
            chance_to_continue,
            cap_feature,
        } => super::nether_end::place_single_block_pillar(
            block,
            can_replace,
            *direction,
            *chance_to_continue,
            cap_feature.as_ref(),
            registry,
            region,
            random,
            origin,
            simplex,
        ),
        FeatureConfig::ProjectedRandomPatchySquare {
            block,
            project_through,
            size,
            max_projection_height,
        } => super::nether_end::place_projected_random_patchy_square(
            block,
            project_through,
            size,
            *max_projection_height,
            region,
            random,
            origin,
        ),
        FeatureConfig::SteppedColumnCluster {
            block,
            continue_through,
            can_replace,
            cannot_place_on,
            cluster_reach,
            column_count,
            column_reach,
            height,
        } => super::nether_end::place_stepped_column_cluster(
            block,
            continue_through,
            can_replace,
            cannot_place_on,
            cluster_reach,
            column_count,
            column_reach,
            height,
            region,
            random,
            origin,
        ),
    }
}

fn pale_moss_side_prop(d: Direction) -> &'static str {
    match d {
        Direction::North => "north",
        Direction::East => "east",
        Direction::South => "south",
        Direction::West => "west",
        _ => "none",
    }
}

fn pale_moss_can_support<const N: usize>(
    region: &FeatureRegion<N>,
    pos: Pos,
    dir: Direction,
) -> bool {
    if dir == Direction::Up {
        return false;
    }
    let n = pos.relative(dir);
    let ns = region.get_block(n.x, n.y, n.z);
    blocks::can_attach_to(ns, dir.opposite())
}

fn pale_moss_has_faces(state: u16) -> bool {
    if blocks::property(state, "bottom") == Some("true") {
        return true;
    }
    for d in Direction::HORIZONTAL {
        if blocks::property(state, pale_moss_side_prop(d)) != Some("none") {
            return true;
        }
    }
    false
}

fn pale_moss_get_updated_state<const N: usize>(
    state_in: u16,
    region: &FeatureRegion<N>,
    pos: Pos,
    force_base: bool,
) -> u16 {
    let mut state = state_in;
    let mut base = force_base || blocks::property(state, "bottom") == Some("true");
    let base_prop = blocks::property(state, "bottom") == Some("true");
    let mut above_state: Option<u16> = None;
    let mut below_state: Option<u16> = None;
    for dir in Direction::HORIZONTAL {
        let prop = pale_moss_side_prop(dir);
        let mut side: &'static str = if pale_moss_can_support(region, pos, dir) {
            if base {
                "low"
            } else {
                blocks::property(state, prop).unwrap_or("none")
            }
        } else {
            "none"
        };
        if side == "low" {
            let above =
                *above_state.get_or_insert_with(|| region.get_block(pos.x, pos.y + 1, pos.z));
            if blocks::block_name(above) == "pale_moss_carpet"
                && blocks::property(above, prop) != Some("none")
                && blocks::property(above, "bottom") == Some("false")
            {
                side = "tall";
            }
            if !base_prop {
                let below =
                    *below_state.get_or_insert_with(|| region.get_block(pos.x, pos.y - 1, pos.z));
                if blocks::block_name(below) == "pale_moss_carpet"
                    && blocks::property(below, prop) == Some("none")
                {
                    side = "none";
                }
            }
        }
        state = blocks::with_property(state, prop, side);
    }
    base = base && true;
    let _ = base;
    state
}

fn pale_moss_create_topper<const N: usize>(region: &mut FeatureRegion<N>, pos: Pos) -> u16 {
    let above_pos = Pos::new(pos.x, pos.y + 1, pos.z);
    let above_state = region.get_block(above_pos.x, above_pos.y, above_pos.z);
    let is_carpet = blocks::block_name(above_state) == "pale_moss_carpet";
    if (is_carpet && blocks::property(above_state, "bottom") == Some("true"))
        || (!is_carpet && !blocks::can_be_replaced(above_state))
    {
        return 0;
    }
    let carpet =
        blocks::with_property(blocks::default_state("pale_moss_carpet"), "bottom", "false");
    let mut updated = pale_moss_get_updated_state(carpet, region, above_pos, true);
    for dir in Direction::HORIZONTAL {
        let prop = pale_moss_side_prop(dir);
        if blocks::property(updated, prop) != Some("none") && !region.level_random.next_bool() {
            updated = blocks::with_property(updated, prop, "none");
        }
    }
    if pale_moss_has_faces(updated) && updated != above_state {
        updated
    } else {
        0
    }
}

fn pale_moss_place_at<const N: usize>(region: &mut FeatureRegion<N>, pos: Pos, flags: u32) {
    let default_state = blocks::default_state("pale_moss_carpet");
    let state = pale_moss_get_updated_state(default_state, region, pos, true);
    region.set_block_with_flags(pos.x, pos.y, pos.z, state, flags);
    let topper = pale_moss_create_topper(region, pos);
    if !blocks::is_air(topper) {
        let above = pos.above();
        region.set_block_with_flags(above.x, above.y, above.z, topper, flags);
        let updated = pale_moss_get_updated_state(state, region, pos, true);
        region.set_block_with_flags(pos.x, pos.y, pos.z, updated, flags);
    }
}

fn place_block_pile<const N: usize>(
    state_provider: &StateProvider,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    if origin.y < region.min_y + 5 {
        return false;
    }
    let xr = 2 + random.next_int_bound(2);
    let zr = 2 + random.next_int_bound(2);
    // `BlockPos.betweenClosed` iterates X innermost, then Y, then Z.
    for z in origin.z - zr..=origin.z + zr {
        for y in origin.y..=origin.y + 1 {
            for x in origin.x - xr..=origin.x + xr {
                let xd = origin.x - x;
                let zd = origin.z - z;
                let dist2 = (xd * xd + zd * zd) as f32;
                let cond = dist2 <= random.next_float() * 10.0f32 - random.next_float() * 6.0f32;
                if !cond && random.next_float() >= 0.031f32 {
                    continue;
                }
                let pos = Pos::new(x, y, z);
                if !region.is_empty_block(x, y, z) {
                    continue;
                }
                let below = region.get_block(x, y - 1, z);
                let may_place = if blocks::block_name(below) == "dirt_path" {
                    random.next_bool()
                } else {
                    blocks::is_face_sturdy(below, Direction::Up)
                };
                if may_place {
                    let state = state_provider.get_state(region, random, pos);
                    region.set_block_pos_with_flags(pos, state, 260);
                }
            }
        }
    }
    true
}

fn place_simple_block<const N: usize>(
    provider: &StateProvider,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    let state = match provider.get_optional_state(region, random, origin) {
        Some(s) => s,
        None => return false,
    };
    if !region.can_survive(state, origin.x, origin.y, origin.z) {
        return false;
    }
    let name = blocks::block_name(state);
    if matches!(
        name,
        "tall_grass"
            | "large_fern"
            | "sunflower"
            | "lilac"
            | "rose_bush"
            | "peony"
            | "tall_seagrass"
            | "small_dripleaf"
    ) {
        let above_pos = origin.above();
        let above_state = region.get_block(above_pos.x, above_pos.y, above_pos.z);
        if !blocks::is_air(above_state)
            && (blocks::fluid_state(state) != blocks::fluid_state(above_state)
                || !blocks::can_be_replaced(above_state))
        {
            return false;
        }
        // DoublePlantBlock.placeAt
        let mut lower_state = state;
        let mut upper_state = state;
        if blocks::property(lower_state, "half").is_some() {
            lower_state = blocks::with_property(lower_state, "half", "lower");
            upper_state = blocks::with_property(upper_state, "half", "upper");
        }
        if blocks::property(lower_state, "waterlogged").is_some() {
            let wl = region.get_fluid(origin.x, origin.y, origin.z).is_water();
            lower_state = blocks::with_property(
                lower_state,
                "waterlogged",
                if wl { "true" } else { "false" },
            );
        }
        if blocks::property(upper_state, "waterlogged").is_some() {
            let wl = region
                .get_fluid(above_pos.x, above_pos.y, above_pos.z)
                .is_water();
            upper_state = blocks::with_property(
                upper_state,
                "waterlogged",
                if wl { "true" } else { "false" },
            );
        }
        region.set_block_pos(origin, lower_state);
        region.set_block_pos(above_pos, upper_state);
    } else if name == "pale_moss_carpet" {
        pale_moss_place_at(region, origin, 2);
    } else {
        region.set_block_pos(origin, state);
    }
    true
}

fn place_ore<const N: usize>(
    targets: &[super::config::OreTarget],
    size: i32,
    discard_chance: f32,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    let dir = random.next_float() * core::f32::consts::PI;
    let spread_xy = size as f32 / 8.0f32;
    let max_radius = mth_ceil_f32((size as f32 / 16.0f32 * 2.0f32 + 1.0f32) / 2.0f32);
    let x0 = origin.x as f64 + libm::sin(dir as f64) * spread_xy as f64;
    let x1 = origin.x as f64 - libm::sin(dir as f64) * spread_xy as f64;
    let z0 = origin.z as f64 + libm::cos(dir as f64) * spread_xy as f64;
    let z1 = origin.z as f64 - libm::cos(dir as f64) * spread_xy as f64;
    let y0 = origin.y as f64 + (random.next_int_bound(3) - 2) as f64;
    let y1 = origin.y as f64 + (random.next_int_bound(3) - 2) as f64;
    let x_start = origin.x - mth_ceil_f32(spread_xy) - max_radius;
    let y_start = origin.y - 2 - max_radius;
    let z_start = origin.z - mth_ceil_f32(spread_xy) - max_radius;
    let size_xz = 2 * (mth_ceil_f32(spread_xy) + max_radius);
    if !region.any_height_matches(
        HeightmapType::OceanFloorWg,
        x_start,
        z_start,
        x_start + size_xz - 1,
        z_start + size_xz - 1,
        y_start,
        i32::MAX,
    ) {
        return false;
    }
    do_place_ore(
        targets,
        size,
        discard_chance,
        region,
        random,
        x0,
        x1,
        z0,
        z1,
        y0,
        y1,
        x_start,
        z_start,
        size_xz,
    )
}

#[allow(clippy::too_many_arguments)]
fn do_place_ore<const N: usize>(
    targets: &[super::config::OreTarget],
    size: i32,
    discard_chance: f32,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    x0: f64,
    x1: f64,
    z0: f64,
    z1: f64,
    y0: f64,
    y1: f64,
    x_start: i32,
    z_start: i32,
    size_xz: i32,
) -> bool {
    let mut placed = 0i32;
    let mut data = vec![0.0f64; (size * 4) as usize];
    let mut max_radius = 0.0f64;
    for i in 0..size {
        let step = i as f32 / size as f32;
        let xx = crate::math::lerp_f64(step as f64, x0, x1);
        let yy = crate::math::lerp_f64(step as f64, y0, y1);
        let zz = crate::math::lerp_f64(step as f64, z0, z1);
        let ss = random.next_double() * size as f64 / 16.0f64;
        let r = ((mth_sin((core::f32::consts::PI * step) as f64) + 1.0f32) as f64 * ss + 1.0) / 2.0;
        data[(i * 4) as usize] = xx;
        data[(i * 4 + 1) as usize] = yy;
        data[(i * 4 + 2) as usize] = zz;
        data[(i * 4 + 3) as usize] = r;
        max_radius = max_radius.max(r);
    }
    let step_dist =
        libm::sqrt((x1 - x0) * (x1 - x0) + (y1 - y0) * (y1 - y0) + (z1 - z0) * (z1 - z0))
            / size as f64;
    for i in 0..size - 1 {
        if data[(i * 4 + 3) as usize] <= 0.0 {
            continue;
        }
        let radius = data[(i * 4 + 3) as usize];
        for j in i + 1..size {
            let other_radius = data[(j * 4 + 3) as usize];
            if other_radius <= 0.0 {
                continue;
            }
            let dist = (j - i) as f64 * step_dist;
            let dr = radius - other_radius;
            if dr * dr > dist * dist {
                if dr <= 0.0 {
                    data[(i * 4 + 3) as usize] = -1.0;
                    break;
                }
                data[(j * 4 + 3) as usize] = -1.0;
            }
            if dist > max_radius {
                break;
            }
        }
    }
    let lowest_allowed_y = region.min_y;
    let highest_allowed_y = region.min_y + region.height - 1;
    let grid_max_x = x_start + size_xz - 1;
    let grid_max_z = z_start + size_xz - 1;
    let mut column_min_y = vec![i32::MAX; (size_xz * size_xz) as usize];
    let mut column_max_y = vec![i32::MIN; (size_xz * size_xz) as usize];
    let mut touched_min_x = size_xz;
    let mut touched_max_x = -1;
    let mut touched_min_z = size_xz;
    let mut touched_max_z = -1;
    for ix in 0..size {
        let r = data[(ix * 4 + 3) as usize];
        if r < 0.0 {
            continue;
        }
        let r_sq = r * r;
        let xx = data[(ix * 4) as usize];
        let yy = data[(ix * 4 + 1) as usize];
        let zz = data[(ix * 4 + 2) as usize];
        let x_min = mth_floor_f64(xx - r).max(x_start);
        let z_min = mth_floor_f64(zz - r).max(z_start);
        let x_max = clamp_i64_to_i32(mth_floor_f64(xx + r) as i64, x_min, grid_max_x);
        let z_max = clamp_i64_to_i32(mth_floor_f64(zz + r) as i64, z_min, grid_max_z);
        touched_min_x = touched_min_x.min(x_min - x_start);
        touched_max_x = touched_max_x.max(x_max - x_start);
        touched_min_z = touched_min_z.min(z_min - z_start);
        touched_max_z = touched_max_z.max(z_max - z_start);
        for x in x_min..=x_max {
            let dx = x as f64 + 0.5 - xx;
            let remaining_after_x_sq = r_sq - dx * dx;
            if remaining_after_x_sq <= 0.0 {
                continue;
            }
            let row_offset = (x - x_start) * size_xz - z_start;
            for z in z_min..=z_max {
                let dz = z as f64 + 0.5 - zz;
                let remaining_sq = remaining_after_x_sq - dz * dz;
                if remaining_sq <= 0.0 {
                    continue;
                }
                let half_span = libm::sqrt(remaining_sq);
                let y_low = lower_max(mth_floor_f64(yy - 0.5 - half_span) + 1, lowest_allowed_y);
                let y_high = upper_min(mth_ceil_f64_i(yy - 0.5 + half_span) - 1, highest_allowed_y);
                if y_low <= y_high {
                    let index = (row_offset + z) as usize;
                    column_min_y[index] = column_min_y[index].min(y_low);
                    column_max_y[index] = column_max_y[index].max(y_high);
                }
            }
        }
    }
    for grid_x in touched_min_x..=touched_max_x {
        let xx = x_start + grid_x;
        let row_offset = grid_x * size_xz;
        for grid_z in touched_min_z..=touched_max_z {
            let index = (row_offset + grid_z) as usize;
            let y_min = column_min_y[index];
            if y_min == i32::MAX {
                continue;
            }
            let y_max = column_max_y[index];
            let zx = z_start + grid_z;
            let can_write = region.is_within_write_zone(xx, zx);
            if !can_write {
                continue;
            }
            for y in y_min..=y_max {
                let state = region.get_block(xx, y, zx);
                let ore_pos = Pos::new(xx, y, zx);
                for target in targets {
                    if target.target.test(state, ore_pos, random) {
                        let allowed = if discard_chance > 0.0 && discard_chance < 1.0 {
                            random.next_float() >= discard_chance
                                || !ore_adjacent_to_air(region, ore_pos)
                        } else if discard_chance <= 0.0 {
                            true
                        } else {
                            !ore_adjacent_to_air(region, ore_pos)
                        };
                        if allowed {
                            region.set_block_pos(ore_pos, target.state);
                            placed += 1;
                        }
                        break;
                    }
                }
            }
        }
    }
    placed > 0
}

fn lower_max(a: i32, b: i32) -> i32 {
    a.max(b)
}
fn upper_min(a: i32, b: i32) -> i32 {
    a.min(b)
}

fn mth_ceil_f32(v: f32) -> i32 {
    libm::ceilf(v) as i32
}
fn mth_ceil_f64_i(v: f64) -> i32 {
    libm::ceil(v) as i32
}
fn ore_adjacent_to_air<const N: usize>(region: &FeatureRegion<N>, pos: Pos) -> bool {
    for d in Direction::VALUES {
        let n = pos.relative(d);
        if blocks::is_air(region.get_block(n.x, n.y, n.z)) {
            return true;
        }
    }
    false
}

fn place_block_column<const N: usize>(
    layers: &[(super::placement::IntProvider, StateProvider)],
    direction: Direction,
    allowed_placement: &super::placement::BlockPredicate,
    prioritize_tip: bool,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    let mut layer_heights = vec![0i32; layers.len()];
    let mut total_height = 0;
    for (i, (height, _)) in layers.iter().enumerate() {
        layer_heights[i] = height.sample(random);
        total_height += layer_heights[i];
    }
    if total_height == 0 {
        return false;
    }
    let mut place_pos = origin;
    let mut next_pos = place_pos.relative(direction);
    for y in 0..total_height {
        if !allowed_placement.test(region, next_pos) {
            // truncate
            let amount_to_remove = total_height - y;
            let dir = if prioritize_tip { 1 } else { -1 };
            let start = if prioritize_tip {
                0
            } else {
                layer_heights.len() as i32 - 1
            };
            let end = if prioritize_tip {
                layer_heights.len() as i32
            } else {
                -1
            };
            let mut i = start;
            let mut remaining = amount_to_remove;
            while i != end && remaining > 0 {
                let this_layer = layer_heights[i as usize];
                let remove = this_layer.min(remaining);
                remaining -= remove;
                layer_heights[i as usize] -= remove;
                i += dir;
            }
            break;
        }
        next_pos = next_pos.relative(direction);
    }
    for (i, (_, provider)) in layers.iter().enumerate() {
        let count = layer_heights[i];
        if count != 0 {
            for _ in 0..count {
                let state = provider.get_state(region, random, place_pos);
                region.set_block_pos(place_pos, state);
                place_pos = place_pos.relative(direction);
            }
        }
    }
    true
}

fn place_disk<const N: usize>(
    state_provider: &StateProvider,
    target: &super::placement::BlockPredicate,
    radius_provider: &super::placement::IntProvider,
    half_height: i32,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    let mut placed_any = false;
    let origin_y = origin.y;
    let top = origin_y + half_height;
    let bottom = origin_y - half_height - 1;
    let r = radius_provider.sample(random);
    for z in origin.z - r..=origin.z + r {
        for x in origin.x - r..=origin.x + r {
            let xd = x - origin.x;
            let zd = z - origin.z;
            if xd * xd + zd * zd <= r * r {
                let mut pos = Pos::new(x, 0, z);
                let mut placed_above = false;
                for y in (bottom + 1..=top).rev() {
                    pos.y = y;
                    if target.test(region, pos) {
                        if let Some(state) = state_provider.get_optional_state(region, random, pos)
                        {
                            region.set_block_pos(pos, state);
                            if !placed_above {
                                region.mark_above_for_post_processing(pos);
                            }
                            placed_any = true;
                            placed_above = true;
                        }
                    } else {
                        placed_above = false;
                    }
                }
            }
        }
    }
    placed_any
}

fn place_spring<const N: usize>(
    state: SpringFluid,
    requires_block_below: bool,
    rock_count: i32,
    hole_count: i32,
    valid_blocks: &BlockSet,
    region: &mut FeatureRegion<N>,
    origin: Pos,
) -> bool {
    let above = origin.above();
    if !valid_blocks.contains(region.get_block(above.x, above.y, above.z)) {
        return false;
    }
    if requires_block_below
        && !valid_blocks.contains(region.get_block(origin.x, origin.y - 1, origin.z))
    {
        return false;
    }
    let current = region.get_block(origin.x, origin.y, origin.z);
    if !blocks::is_air(current) && !valid_blocks.contains(current) {
        return false;
    }
    let mut rocks = 0;
    for p in [
        origin.west(),
        origin.east(),
        origin.north(),
        origin.south(),
        origin.below(),
    ] {
        if valid_blocks.contains(region.get_block(p.x, p.y, p.z)) {
            rocks += 1;
        }
    }
    let mut holes = 0;
    for p in [
        origin.west(),
        origin.east(),
        origin.north(),
        origin.south(),
        origin.below(),
    ] {
        if region.is_empty_block(p.x, p.y, p.z) {
            holes += 1;
        }
    }
    if rocks == rock_count && holes == hole_count {
        region.set_block_pos(origin, state.legacy_state);
        return true;
    }
    false
}

fn place_block_blob<const N: usize>(
    state: u16,
    can_place_on: &super::placement::BlockPredicate,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    mut origin: Pos,
) -> bool {
    while origin.y > region.min_y + 3 && !can_place_on.test(region, origin.below()) {
        origin = origin.below();
    }
    if origin.y <= region.min_y + 3 {
        return false;
    }
    for _ in 0..3 {
        let xr = random.next_int_bound(2);
        let yr = random.next_int_bound(2);
        let zr = random.next_int_bound(2);
        let tr = (xr + yr + zr) as f32 * 0.333f32 + 0.5f32;
        let min_x = origin.x - xr;
        let max_x = origin.x + xr;
        let min_y = origin.y - yr;
        let max_y = origin.y + yr;
        let min_z = origin.z - zr;
        let max_z = origin.z + zr;
        for z in min_z..=max_z {
            for y in min_y..=max_y {
                for x in min_x..=max_x {
                    let block_pos = Pos::new(x, y, z);
                    if block_pos.dist_sqr(origin) as f32 <= tr * tr {
                        region.set_block_pos(block_pos, state);
                    }
                }
            }
        }
        origin = origin.offset(
            -1 + random.next_int_bound(2),
            -random.next_int_bound(2),
            -1 + random.next_int_bound(2),
        );
    }
    true
}

fn place_blue_ice<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    let sea_level = region.sea_level;
    if origin.y > sea_level - 1 {
        return false;
    }
    let orb = region.get_block(origin.x, origin.y, origin.z);
    let ob = region.get_block(origin.x, origin.y - 1, origin.z);
    if blocks::block_name(orb) != "water" && blocks::block_name(ob) != "water" {
        return false;
    }
    let mut found_packed_ice = false;
    for dir in Direction::VALUES {
        if dir != Direction::Down {
            let p = origin.relative(dir);
            if blocks::block_name(region.get_block(p.x, p.y, p.z)) == "packed_ice" {
                found_packed_ice = true;
                break;
            }
        }
    }
    if !found_packed_ice {
        return false;
    }
    let blue_ice = blocks::default_state("blue_ice");
    region.set_block_pos(origin, blue_ice);
    for _ in 0..200 {
        let y_off = random.next_int_bound(5) - random.next_int_bound(6);
        let mut xz_diff = 3;
        if y_off < 2 {
            xz_diff += y_off / 2;
        }
        if xz_diff >= 1 {
            let px = origin.x + random.next_int_bound(xz_diff) - random.next_int_bound(xz_diff);
            let pz = origin.z + random.next_int_bound(xz_diff) - random.next_int_bound(xz_diff);
            let place_pos = Pos::new(px, origin.y + y_off, pz);
            let place_state = region.get_block(px, place_pos.y, pz);
            let pname = blocks::block_name(place_state);
            if blocks::is_air(place_state)
                || pname == "water"
                || pname == "packed_ice"
                || pname == "ice"
            {
                for dir in Direction::VALUES {
                    let rel = place_pos.relative(dir);
                    if blocks::block_name(region.get_block(rel.x, rel.y, rel.z)) == "blue_ice" {
                        region.set_block_pos(place_pos, blue_ice);
                        break;
                    }
                }
            }
        }
    }
    true
}

fn place_bamboo<const N: usize>(
    probability: f32,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    let mut placed = 0;
    let mut bamboo_pos = origin;
    if region.is_empty_block(bamboo_pos.x, bamboo_pos.y, bamboo_pos.z) {
        let bamboo_default = blocks::default_state("bamboo");
        if region.can_survive(bamboo_default, bamboo_pos.x, bamboo_pos.y, bamboo_pos.z) {
            let height = random.next_int_bound(12) + 5;
            if random.next_float() < probability {
                let r = random.next_int_bound(4) + 1;
                for xx in origin.x - r..=origin.x + r {
                    for zz in origin.z - r..=origin.z + r {
                        let xd = xx - origin.x;
                        let zd = zz - origin.z;
                        if xd * xd + zd * zd <= r * r {
                            let y = region.get_height(HeightmapType::WorldSurface, xx, zz) - 1;
                            let state = region.get_block(xx, y, zz);
                            if blocks::is_in_tag(state, "beneath_bamboo_podzol_replaceable") {
                                region.set_block(xx, y, zz, blocks::default_state("podzol"));
                            }
                        }
                    }
                }
            }
            let mut trunk = blocks::default_state("bamboo");
            trunk = blocks::with_property(trunk, "age", "1");
            trunk = blocks::with_property(trunk, "leaves", "none");
            trunk = blocks::with_property(trunk, "stage", "0");
            let mut final_large = blocks::with_property(trunk, "leaves", "large");
            final_large = blocks::with_property(final_large, "stage", "1");
            let top_large = blocks::with_property(trunk, "leaves", "large");
            let top_small = blocks::with_property(trunk, "leaves", "small");
            for _ in 0..height {
                if !region.is_empty_block(bamboo_pos.x, bamboo_pos.y, bamboo_pos.z) {
                    break;
                }
                region.set_block_pos(bamboo_pos, trunk);
                bamboo_pos = bamboo_pos.above();
            }
            if bamboo_pos.y - origin.y >= 3 {
                region.set_block_pos(bamboo_pos, final_large);
                let below1 = bamboo_pos.below();
                region.set_block_pos(below1, top_large);
                let below2 = below1.below();
                region.set_block_pos(below2, top_small);
            }
        }
        placed += 1;
    }
    placed > 0
}

fn place_spike<const N: usize>(
    state: u16,
    can_place_on: &super::placement::BlockPredicate,
    can_replace: &super::placement::BlockPredicate,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    mut origin: Pos,
) -> bool {
    while region.is_empty_block(origin.x, origin.y, origin.z) && origin.y > region.min_y + 2 {
        origin = origin.below();
    }
    if !can_place_on.test(region, origin) {
        return false;
    }
    origin = origin.above_n(random.next_int_bound(4));
    let height = random.next_int_bound(4) + 7;
    let width = height / 4 + random.next_int_bound(2);
    if width > 1 && random.next_int_bound(60) == 0 {
        origin = origin.above_n(10 + random.next_int_bound(30));
    }
    for y_off in 0..height {
        let scale = (1.0f32 - y_off as f32 / height as f32) * width as f32;
        let new_width = mth_ceil_f32(scale);
        for xo in -new_width..=new_width {
            let dx = xo.abs() as f32 - 0.25f32;
            for zo in -new_width..=new_width {
                let dz = zo.abs() as f32 - 0.25f32;
                if (xo == 0 && zo == 0
                    || (dx * dx + dz * dz).partial_cmp(&(scale * scale))
                        != Some(core::cmp::Ordering::Greater))
                    && (xo != -new_width && xo != new_width && zo != -new_width && zo != new_width
                        || random.next_float().partial_cmp(&0.75f32)
                            != Some(core::cmp::Ordering::Greater))
                {
                    let positive = origin.offset(xo, y_off, zo);
                    let s = region.get_block(positive.x, positive.y, positive.z);
                    if blocks::is_air(s) || can_replace.test(region, positive) {
                        region.set_block_pos(positive, state);
                    }
                    if y_off != 0 && new_width > 1 {
                        let negative = origin.offset(xo, -y_off, zo);
                        let s = region.get_block(negative.x, negative.y, negative.z);
                        if blocks::is_air(s) || can_replace.test(region, negative) {
                            region.set_block_pos(negative, state);
                        }
                    }
                }
            }
        }
    }
    let pillar_width = (width - 1).clamp(0, 1);
    for xo in -pillar_width..=pillar_width {
        for zox in -pillar_width..=pillar_width {
            let mut cursor = origin.offset(xo, -1, zox);
            let mut run_length = 50;
            if xo.abs() == 1 && zox.abs() == 1 {
                run_length = random.next_int_bound(5);
            }
            while cursor.y > 50 {
                let s = region.get_block(cursor.x, cursor.y, cursor.z);
                if !blocks::is_air(s) && !can_replace.test(region, cursor) && s != state {
                    break;
                }
                region.set_block_pos(cursor, state);
                cursor = cursor.below();
                run_length -= 1;
                if run_length <= 0 {
                    cursor = cursor.below_n(random.next_int_bound(5) + 1);
                    run_length = random.next_int_bound(5);
                }
            }
        }
    }
    true
}

fn clamp_i64_to_i32(v: i64, min: i32, max: i32) -> i32 {
    if v < min as i64 {
        min
    } else if v > max as i64 {
        max
    } else {
        v as i32
    }
}

#[allow(clippy::too_many_arguments)]
fn place_lake<const N: usize>(
    fluid_provider: &StateProvider,
    barrier_provider: &StateProvider,
    can_place_feature: &super::placement::BlockPredicate,
    can_replace_with_air_or_fluid: &super::placement::BlockPredicate,
    can_replace_with_barrier: &super::placement::BlockPredicate,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin_in: Pos,
    registry: &FeatureRegistry,
) -> bool {
    if origin_in.y <= region.min_y + 4 {
        return false;
    }
    let origin = origin_in.offset(-8, -4, -8);
    let mut grid = vec![false; 2048];
    let spots = random.next_int_bound(4) + 4;
    for _ in 0..spots {
        let xr = random.next_double() * 6.0 + 3.0;
        let yr = random.next_double() * 4.0 + 2.0;
        let zr = random.next_double() * 6.0 + 3.0;
        let xp = random.next_double() * (16.0 - xr - 2.0) + 1.0 + xr / 2.0;
        let yp = random.next_double() * (8.0 - yr - 4.0) + 2.0 + yr / 2.0;
        let zp = random.next_double() * (16.0 - zr - 2.0) + 1.0 + zr / 2.0;
        for xx in 1..15 {
            for zz in 1..15 {
                for yy in 1..7 {
                    let xd = (xx as f64 - xp) / (xr / 2.0);
                    let yd = (yy as f64 - yp) / (yr / 2.0);
                    let zd = (zz as f64 - zp) / (zr / 2.0);
                    let d = xd * xd + yd * yd + zd * zd;
                    if d < 1.0 {
                        grid[((xx * 16 + zz) * 8 + yy) as usize] = true;
                    }
                }
            }
        }
    }
    let fluid = fluid_provider.get_state(region, random, origin);
    for xx in 0..16 {
        for zz in 0..16 {
            for yyx in 0..8 {
                let idx = |x: i32, z: i32, y: i32| ((x * 16 + z) * 8 + y) as usize;
                let check = !grid[idx(xx, zz, yyx)]
                    && (xx < 15 && grid[idx(xx + 1, zz, yyx)]
                        || xx > 0 && grid[idx(xx - 1, zz, yyx)]
                        || zz < 15 && grid[idx(xx, zz + 1, yyx)]
                        || zz > 0 && grid[idx(xx, zz - 1, yyx)]
                        || yyx < 7 && grid[idx(xx, zz, yyx + 1)]
                        || yyx > 0 && grid[idx(xx, zz, yyx - 1)]);
                if check {
                    let offset_pos = origin.offset(xx, yyx, zz);
                    let block_state = region.get_block(offset_pos.x, offset_pos.y, offset_pos.z);
                    if yyx >= 4 && blocks::is_liquid(block_state) {
                        return false;
                    }
                    if yyx < 4 && !blocks::is_solid(block_state) && block_state != fluid {
                        return false;
                    }
                    if !can_place_feature.test(region, offset_pos) {
                        return false;
                    }
                }
            }
        }
    }
    let cave_air = blocks::default_state("cave_air");
    for xx in 0..16 {
        for zz in 0..16 {
            for yyxx in 0..8 {
                if grid[((xx * 16 + zz) * 8 + yyxx) as usize] {
                    let place_pos = origin.offset(xx, yyxx, zz);
                    if can_replace_with_air_or_fluid.test(region, place_pos) {
                        let place_air = yyxx >= 4;
                        region.set_block_pos(place_pos, if place_air { cave_air } else { fluid });
                        if place_air {
                            // level.scheduleTick(AIR, 0) has no block-state effect
                            // inside postProcessGeneration, but the explicit mark does.
                            region.mark_above_for_post_processing(place_pos);
                        }
                    }
                }
            }
        }
    }
    let barrier = barrier_provider.get_state(region, random, origin);
    if !blocks::is_air(barrier) {
        for xx in 0..16 {
            for zz in 0..16 {
                for yyxxx in 0..8 {
                    let idx = |x: i32, z: i32, y: i32| ((x * 16 + z) * 8 + y) as usize;
                    let check = !grid[idx(xx, zz, yyxxx)]
                        && (xx < 15 && grid[idx(xx + 1, zz, yyxxx)]
                            || xx > 0 && grid[idx(xx - 1, zz, yyxxx)]
                            || zz < 15 && grid[idx(xx, zz + 1, yyxxx)]
                            || zz > 0 && grid[idx(xx, zz - 1, yyxxx)]
                            || yyxxx < 7 && grid[idx(xx, zz, yyxxx + 1)]
                            || yyxxx > 0 && grid[idx(xx, zz, yyxxx - 1)]);
                    if check && (yyxxx < 4 || random.next_int_bound(2) != 0) {
                        let offset = origin.offset(xx, yyxxx, zz);
                        let block_state = region.get_block(offset.x, offset.y, offset.z);
                        if blocks::is_solid(block_state)
                            && can_replace_with_barrier.test(region, offset)
                        {
                            region.set_block_pos(offset, barrier);
                            region.mark_above_for_post_processing(offset);
                        }
                    }
                }
            }
        }
    }
    if blocks::fluid_state(fluid).is_water() {
        for xx in 0..16 {
            for zz in 0..16 {
                let offset = origin.offset(xx, 4, zz);
                let state = region.get_block(offset.x, offset.y, offset.z);
                let fluid_at = region.get_fluid(offset.x, offset.y, offset.z);
                let biome = region.get_biome(offset.x, offset.y, offset.z);
                let cold = registry.climate.cold_enough_to_snow(
                    biome,
                    offset.x,
                    offset.y,
                    offset.z,
                    region.sea_level,
                );
                let should_freeze = cold
                    && region.is_inside_build_height(offset.y)
                    && blocks::block_name(state) == "water"
                    && fluid_at.is_water()
                    && fluid_at.is_source();
                if should_freeze && can_replace_with_air_or_fluid.test(region, offset) {
                    region.set_block_pos(offset, blocks::default_state("ice"));
                }
            }
        }
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn place_huge_mushroom<const N: usize>(
    red: bool,
    cap_provider: &StateProvider,
    stem_provider: &StateProvider,
    foliage_radius: i32,
    can_place_on: &super::placement::BlockPredicate,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    let mut tree_height = random.next_int_bound(3) + 4;
    if random.next_int_bound(12) == 0 {
        tree_height *= 2;
    }
    // isValidPosition
    let y = origin.y;
    if y < region.min_y + 1 || y + tree_height + 1 > region.min_y + region.height - 1 {
        return false;
    }
    if !can_place_on.test(region, origin.below()) {
        return false;
    }
    for dy in 0..=tree_height {
        // Java calls `getTreeRadiusForHeight(-1, -1, foliageRadius, dy)`.
        // For the red mushroom that makes every branch compare against -1,
        // so the validity radius is always zero. The brown mushroom only
        // depends on `dy`.
        let radius = if red || dy <= 3 { 0 } else { foliage_radius };
        for dx in -radius..=radius {
            for dz in -radius..=radius {
                let state = region.get_block(origin.x + dx, origin.y + dy, origin.z + dz);
                if !blocks::is_air(state) && !blocks::is_in_tag(state, "leaves") {
                    return false;
                }
            }
        }
    }
    let cap_name = if red {
        "red_mushroom_block"
    } else {
        "brown_mushroom_block"
    };
    let cap_default = blocks::default_state(cap_name);
    if red {
        for dy in tree_height - 3..=tree_height {
            let radius = if dy < tree_height {
                foliage_radius
            } else {
                foliage_radius - 1
            };
            let center = foliage_radius - 2;
            for dx in -radius..=radius {
                for dz in -radius..=radius {
                    let min_x = dx == -radius;
                    let max_x = dx == radius;
                    let min_z = dz == -radius;
                    let max_z = dz == radius;
                    let x_edge = min_x || max_x;
                    let z_edge = min_z || max_z;
                    if dy >= tree_height || x_edge != z_edge {
                        let pos = origin.offset(dx, dy, dz);
                        let mut state = cap_provider.get_state(region, random, origin);
                        state = blocks::set_property_opt(
                            state,
                            "up",
                            if dy >= tree_height - 1 {
                                "true"
                            } else {
                                "false"
                            },
                        );
                        state = blocks::set_property_opt(
                            state,
                            "west",
                            if dx < -center { "true" } else { "false" },
                        );
                        state = blocks::set_property_opt(
                            state,
                            "east",
                            if dx > center { "true" } else { "false" },
                        );
                        state = blocks::set_property_opt(
                            state,
                            "north",
                            if dz < -center { "true" } else { "false" },
                        );
                        state = blocks::set_property_opt(
                            state,
                            "south",
                            if dz > center { "true" } else { "false" },
                        );
                        let current = region.get_block(pos.x, pos.y, pos.z);
                        if blocks::is_air(current)
                            || blocks::is_in_tag(current, "replaceable_by_mushrooms")
                        {
                            region.set_block_pos(pos, state);
                        }
                    }
                }
            }
        }
    } else {
        for dx in -foliage_radius..=foliage_radius {
            for dz in -foliage_radius..=foliage_radius {
                let min_x = dx == -foliage_radius;
                let max_x = dx == foliage_radius;
                let min_z = dz == -foliage_radius;
                let max_z = dz == foliage_radius;
                let x_edge = min_x || max_x;
                let z_edge = min_z || max_z;
                if !x_edge || !z_edge {
                    let pos = origin.offset(dx, tree_height, dz);
                    let west = min_x || (z_edge && dx == 1 - foliage_radius);
                    let east = max_x || (z_edge && dx == foliage_radius - 1);
                    let north = min_z || (x_edge && dz == 1 - foliage_radius);
                    let south = max_z || (x_edge && dz == foliage_radius - 1);
                    let mut state = cap_provider.get_state(region, random, origin);
                    state = blocks::set_property_opt(
                        state,
                        "west",
                        if west { "true" } else { "false" },
                    );
                    state = blocks::set_property_opt(
                        state,
                        "east",
                        if east { "true" } else { "false" },
                    );
                    state = blocks::set_property_opt(
                        state,
                        "north",
                        if north { "true" } else { "false" },
                    );
                    state = blocks::set_property_opt(
                        state,
                        "south",
                        if south { "true" } else { "false" },
                    );
                    let current = region.get_block(pos.x, pos.y, pos.z);
                    if blocks::is_air(current)
                        || blocks::is_in_tag(current, "replaceable_by_mushrooms")
                    {
                        region.set_block_pos(pos, state);
                    }
                }
            }
        }
    }
    for dy in 0..tree_height {
        let pos = origin.above_n(dy);
        let state = stem_provider.get_state(region, random, origin);
        let current = region.get_block(pos.x, pos.y, pos.z);
        if blocks::is_air(current) || blocks::is_in_tag(current, "replaceable_by_mushrooms") {
            region.set_block_pos(pos, state);
        }
    }
    let _ = cap_default;
    true
}

#[allow(clippy::too_many_arguments)]
fn place_fallen_tree<const N: usize>(
    trunk_provider: &StateProvider,
    log_length_provider: &super::placement::IntProvider,
    stump_decorators: &[TreeDecorator],
    log_decorators: &[TreeDecorator],
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
    registry: &FeatureRegistry,
    simplex: &SimplexNoise,
) -> bool {
    // placeStump
    let state = trunk_provider.get_state(region, random, origin);
    region.set_block_pos(origin, state);
    region.mark_above_for_post_processing(origin);
    let mut stump_logs = JavaPosSet::new();
    stump_logs.insert(origin);
    decorate_fallen_logs(
        region,
        random,
        &stump_logs,
        stump_decorators,
        registry,
        simplex,
    );

    let direction = Direction::random_horizontal(random);
    let log_length = log_length_provider.sample(random) - 2;
    let mut log_start_pos = rel_dir_fallen(origin, direction, 2 + random.next_int_bound(2));
    log_start_pos.y += 1;
    for _ in 0..6 {
        if fallen_may_place_on(region, log_start_pos) {
            break;
        }
        log_start_pos.y -= 1;
    }
    if fallen_can_place_entire_log(region, log_length, &mut log_start_pos, direction) {
        let mut fallen_log = JavaPosSet::new();
        let mut cursor = log_start_pos;
        for _ in 0..log_length {
            let mut s = trunk_provider.get_state(region, random, cursor);
            if blocks::property(s, "axis").is_some() {
                s = blocks::with_property(s, "axis", direction.axis().name());
            }
            fallen_log.insert(cursor);
            region.set_block_pos(cursor, s);
            region.mark_above_for_post_processing(cursor);
            cursor = cursor.relative(direction);
        }
        decorate_fallen_logs(
            region,
            random,
            &fallen_log,
            log_decorators,
            registry,
            simplex,
        );
    }
    true
}

fn rel_dir_fallen(pos: Pos, dir: Direction, n: i32) -> Pos {
    pos.offset(dir.step_x() * n, dir.step_y() * n, dir.step_z() * n)
}

fn fallen_is_over_solid_ground<const N: usize>(region: &FeatureRegion<N>, pos: Pos) -> bool {
    let below = region.get_block(pos.x, pos.y - 1, pos.z);
    blocks::is_face_sturdy(below, Direction::Up)
}

fn fallen_may_place_on<const N: usize>(region: &FeatureRegion<N>, pos: Pos) -> bool {
    let state = region.get_block(pos.x, pos.y, pos.z);
    (blocks::is_air(state) || blocks::is_in_tag(state, "replaceable_by_trees"))
        && fallen_is_over_solid_ground(region, pos)
}

fn fallen_can_place_entire_log<const N: usize>(
    region: &FeatureRegion<N>,
    log_length: i32,
    log_start_pos: &mut Pos,
    direction: Direction,
) -> bool {
    let mut gap = 0;
    for _ in 0..log_length {
        let state = region.get_block(log_start_pos.x, log_start_pos.y, log_start_pos.z);
        if !(blocks::is_air(state) || blocks::is_in_tag(state, "replaceable_by_trees")) {
            return false;
        }
        if !fallen_is_over_solid_ground(region, *log_start_pos) {
            gap += 1;
            if gap > 2 {
                return false;
            }
        } else {
            gap = 0;
        }
        *log_start_pos = log_start_pos.relative(direction);
    }
    *log_start_pos = rel_dir_fallen(*log_start_pos, direction.opposite(), log_length);
    true
}

fn decorate_fallen_logs<const N: usize>(
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    logs: &JavaPosSet,
    decorators: &[TreeDecorator],
    registry: &FeatureRegistry,
    simplex: &SimplexNoise,
) {
    let mut pale_cb = |r: &mut FeatureRegion<N>, rng: &mut dyn RandomSource, p: Pos| -> bool {
        match registry.pale_moss_patch() {
            Some(cfg) => place_feature_config(cfg, registry, r, rng, p, simplex),
            None => false,
        }
    };
    if !decorators.is_empty() {
        tree::decorate_logs_set(region, random, logs, decorators, &mut pale_cb);
    }
}

#[allow(clippy::too_many_arguments)]
fn place_root_system<const N: usize>(
    tree_feature: &alloc::rc::Rc<PlacedFeature>,
    required_vertical_space_for_tree: i32,
    level_test_distance: i32,
    max_level_deviation: i32,
    root_radius: i32,
    root_replaceable: &BlockSet,
    root_state_provider: &StateProvider,
    root_placement_attempts: i32,
    root_column_max_height: i32,
    hanging_root_radius: i32,
    hanging_roots_vertical_span: i32,
    hanging_root_state_provider: &StateProvider,
    hanging_root_placement_attempts: i32,
    allowed_vertical_water_for_tree: i32,
    allowed_tree_position: &super::placement::BlockPredicate,
    registry: &FeatureRegistry,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
    simplex: &SimplexNoise,
) -> bool {
    if !blocks::is_air(region.get_block(origin.x, origin.y, origin.z)) {
        return false;
    }
    let mut working_pos = origin;
    if root_place_dirt_and_tree(
        tree_feature,
        required_vertical_space_for_tree,
        level_test_distance,
        max_level_deviation,
        root_radius,
        root_replaceable,
        root_state_provider,
        root_placement_attempts,
        root_column_max_height,
        allowed_vertical_water_for_tree,
        allowed_tree_position,
        registry,
        region,
        random,
        &mut working_pos,
        origin,
        simplex,
    ) {
        // placeRoots
        for _ in 0..hanging_root_placement_attempts {
            let dx = random.next_int_bound(hanging_root_radius)
                - random.next_int_bound(hanging_root_radius);
            let dy = random.next_int_bound(hanging_roots_vertical_span)
                - random.next_int_bound(hanging_roots_vertical_span);
            let dz = random.next_int_bound(hanging_root_radius)
                - random.next_int_bound(hanging_root_radius);
            let pos = origin.offset(dx, dy, dz);
            if region.is_empty_block(pos.x, pos.y, pos.z) {
                let target_state = hanging_root_state_provider.get_state(region, random, pos);
                if region.can_survive(target_state, pos.x, pos.y, pos.z)
                    && blocks::is_face_sturdy(
                        region.get_block(pos.x, pos.y + 1, pos.z),
                        Direction::Down,
                    )
                {
                    region.set_block_pos(pos, target_state);
                }
            }
        }
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn root_place_dirt_and_tree<const N: usize>(
    tree_feature: &alloc::rc::Rc<PlacedFeature>,
    required_vertical_space_for_tree: i32,
    level_test_distance: i32,
    max_level_deviation: i32,
    root_radius: i32,
    root_replaceable: &BlockSet,
    root_state_provider: &StateProvider,
    root_placement_attempts: i32,
    root_column_max_height: i32,
    allowed_vertical_water_for_tree: i32,
    allowed_tree_position: &super::placement::BlockPredicate,
    registry: &FeatureRegistry,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    working_pos: &mut Pos,
    origin: Pos,
    simplex: &SimplexNoise,
) -> bool {
    for y in 0..root_column_max_height {
        *working_pos = working_pos.above();
        if region.get_height(HeightmapType::WorldSurface, working_pos.x, working_pos.z)
            < working_pos.y
        {
            return false;
        }
        if allowed_tree_position.test(region, *working_pos)
            && root_space_for_tree(
                region,
                *working_pos,
                required_vertical_space_for_tree,
                allowed_vertical_water_for_tree,
                level_test_distance,
                max_level_deviation,
            )
        {
            let below = working_pos.below();
            let below_state = region.get_block(below.x, below.y, below.z);
            if region.get_fluid(below.x, below.y, below.z).is_lava()
                || !blocks::is_solid(below_state)
            {
                return false;
            }
            if place_placed_feature(
                tree_feature,
                registry,
                region,
                random,
                *working_pos,
                None,
                simplex,
            ) {
                let target_height = origin.y + y;
                let origin_x = origin.x;
                let origin_z = origin.z;
                let mut py = origin.y;
                while py < target_height {
                    let mut dirt_pos = Pos::new(origin_x, py, origin_z);
                    for _ in 0..root_placement_attempts {
                        let dx =
                            random.next_int_bound(root_radius) - random.next_int_bound(root_radius);
                        let dz =
                            random.next_int_bound(root_radius) - random.next_int_bound(root_radius);
                        dirt_pos = dirt_pos.offset(dx, 0, dz);
                        let state = region.get_block(dirt_pos.x, dirt_pos.y, dirt_pos.z);
                        if root_replaceable.contains(state) {
                            let new_state = root_state_provider.get_state(region, random, dirt_pos);
                            region.set_block_pos(dirt_pos, new_state);
                        }
                        dirt_pos.x = origin_x;
                        dirt_pos.z = origin_z;
                    }
                    py += 1;
                }
                return true;
            }
        }
    }
    false
}

fn root_space_for_tree<const N: usize>(
    region: &FeatureRegion<N>,
    pos: Pos,
    required_vertical_space_for_tree: i32,
    allowed_vertical_water_for_tree: i32,
    level_test_distance: i32,
    max_level_deviation: i32,
) -> bool {
    let mut column_up_pos = pos;
    for i in 1..=required_vertical_space_for_tree {
        column_up_pos = column_up_pos.above();
        let state = region.get_block(column_up_pos.x, column_up_pos.y, column_up_pos.z);
        let allowed = if blocks::is_air(state) {
            true
        } else {
            let blocks_above_ground = i + 1;
            blocks_above_ground <= allowed_vertical_water_for_tree
                && blocks::fluid_state(state).is_water()
        };
        if !allowed {
            return false;
        }
    }
    if level_test_distance > 0 {
        let mut corner_pos = pos;
        for ix in 0..4 {
            let dir = Direction::from_2d_data_value(ix);
            corner_pos = rel_dir_fallen(corner_pos, dir, level_test_distance);
            let below = region.get_block(
                corner_pos.x,
                corner_pos.y - max_level_deviation,
                corner_pos.z,
            );
            let above = region.get_block(
                corner_pos.x,
                corner_pos.y + max_level_deviation,
                corner_pos.z,
            );
            if blocks::is_air(below) || !blocks::is_air(above) {
                return false;
            }
            corner_pos = pos;
        }
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn place_multiface_growth<const N: usize>(
    block_name: &str,
    can_be_placed_on: &BlockSet,
    can_place_on_floor: bool,
    can_place_on_ceiling: bool,
    can_place_on_wall: bool,
    search_range: i32,
    chance_of_spreading: f32,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    let origin_state = region.get_block(origin.x, origin.y, origin.z);
    if !multiface_is_air_or_water(origin_state) {
        return false;
    }
    let mut valid_dirs = Vec::new();
    if can_place_on_ceiling {
        valid_dirs.push(Direction::Up);
    }
    if can_place_on_floor {
        valid_dirs.push(Direction::Down);
    }
    if can_place_on_wall {
        valid_dirs.extend_from_slice(&Direction::HORIZONTAL);
    }
    let mut dirs = valid_dirs.clone();
    tree::shuffle(&mut dirs, random);
    if multiface_place_if_possible(
        block_name,
        can_be_placed_on,
        chance_of_spreading,
        region,
        random,
        origin,
        origin_state,
        &dirs,
    ) {
        return true;
    }
    for search_direction in dirs {
        let mut placement_dirs: Vec<Direction> = valid_dirs
            .iter()
            .copied()
            .filter(|d| *d != search_direction.opposite())
            .collect();
        tree::shuffle(&mut placement_dirs, random);
        let pos = origin.relative(search_direction);
        for _ in 0..search_range {
            let state = region.get_block(pos.x, pos.y, pos.z);
            if !multiface_is_air_or_water(state) && blocks::block_name(state) != block_name {
                break;
            }
            if multiface_place_if_possible(
                block_name,
                can_be_placed_on,
                chance_of_spreading,
                region,
                random,
                pos,
                state,
                &placement_dirs,
            ) {
                return true;
            }
        }
    }
    false
}

fn multiface_is_air_or_water(state: u16) -> bool {
    blocks::is_air(state) || blocks::block_name(state) == "water"
}

#[allow(clippy::too_many_arguments)]
fn multiface_place_if_possible<const N: usize>(
    block_name: &str,
    can_be_placed_on: &BlockSet,
    chance_of_spreading: f32,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    pos: Pos,
    old_state: u16,
    placement_directions: &[Direction],
) -> bool {
    for placement_direction in placement_directions {
        let neighbor = pos.relative(*placement_direction);
        let neighbor_state = region.get_block(neighbor.x, neighbor.y, neighbor.z);
        if can_be_placed_on.contains(neighbor_state) {
            if let Some(new_state) = multiface_get_state_for_placement(
                block_name,
                old_state,
                region,
                pos,
                *placement_direction,
            ) {
                region.set_block_pos(pos, new_state);
                region.mark_pos(pos);
                if random.next_float() < chance_of_spreading {
                    multiface_spread_from_face_toward_random_direction(
                        block_name,
                        new_state,
                        region,
                        pos,
                        *placement_direction,
                        random,
                        true,
                    );
                }
                return true;
            } else {
                return false;
            }
        }
    }
    false
}

fn multiface_face_prop(d: Direction) -> &'static str {
    match d {
        Direction::Down => "down",
        Direction::Up => "up",
        Direction::North => "north",
        Direction::South => "south",
        Direction::West => "west",
        Direction::East => "east",
    }
}

fn multiface_has_face(state: u16, d: Direction) -> bool {
    let name = blocks::block_name(state);
    if name == "glow_lichen" || name == "sculk_vein" {
        blocks::property(state, multiface_face_prop(d)) == Some("true")
    } else {
        false
    }
}

fn multiface_is_valid_state_for_placement<const N: usize>(
    level: &FeatureRegion<N>,
    old_state: u16,
    placement_pos: Pos,
    placement_direction: Direction,
) -> bool {
    let old_name = blocks::block_name(old_state);
    let is_multiface = old_name == "glow_lichen" || old_name == "sculk_vein";
    if is_multiface && multiface_has_face(old_state, placement_direction) {
        return false;
    }
    let neighbor_pos = placement_pos.relative(placement_direction);
    let neighbor_state = level.get_block(neighbor_pos.x, neighbor_pos.y, neighbor_pos.z);
    blocks::can_attach_to(neighbor_state, placement_direction.opposite())
}

fn multiface_get_state_for_placement<const N: usize>(
    block_name: &str,
    old_state: u16,
    level: &FeatureRegion<N>,
    placement_pos: Pos,
    placement_direction: Direction,
) -> Option<u16> {
    if !multiface_is_valid_state_for_placement(level, old_state, placement_pos, placement_direction)
    {
        return None;
    }
    let old_name = blocks::block_name(old_state);
    let mut new_state = if old_name == block_name {
        old_state
    } else if blocks::fluid_state(old_state).is_water()
        && blocks::fluid_state(old_state).is_source()
    {
        blocks::with_property(blocks::default_state(block_name), "waterlogged", "true")
    } else {
        blocks::default_state(block_name)
    };
    new_state =
        blocks::set_property_opt(new_state, multiface_face_prop(placement_direction), "true");
    Some(new_state)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum SpreadType {
    SamePosition,
    SamePlane,
    WrapAround,
}

fn multiface_spread_type_pos(
    ty: SpreadType,
    pos: Pos,
    spread_direction: Direction,
    from_face: Direction,
) -> (Pos, Direction) {
    match ty {
        SpreadType::SamePosition => (pos, spread_direction),
        SpreadType::SamePlane => (pos.relative(spread_direction), from_face),
        SpreadType::WrapAround => (
            pos.relative(spread_direction).relative(from_face),
            spread_direction.opposite(),
        ),
    }
}

fn multiface_spread_types(_block_name: &str) -> &'static [SpreadType] {
    &[
        SpreadType::SamePosition,
        SpreadType::SamePlane,
        SpreadType::WrapAround,
    ]
}

fn multiface_is_other_block_valid_as_source(block_name: &str, state: u16) -> bool {
    block_name == "sculk_vein" && blocks::block_name(state) != "sculk_vein"
}

fn multiface_state_can_be_replaced<const N: usize>(
    block_name: &str,
    level: &FeatureRegion<N>,
    source_pos: Pos,
    placement_pos: Pos,
    placement_direction: Direction,
    existing_state: u16,
) -> bool {
    let existing_name = blocks::block_name(existing_state);
    if block_name == "sculk_vein" {
        let against = placement_pos.relative(placement_direction);
        let against_state = level.get_block(against.x, against.y, against.z);
        let an = blocks::block_name(against_state);
        if an != "sculk" && an != "sculk_catalyst" && an != "moving_piston" {
            if source_pos.dist_manhattan(placement_pos) == 2 {
                let neighbor = source_pos.relative(placement_direction.opposite());
                let ns = level.get_block(neighbor.x, neighbor.y, neighbor.z);
                if blocks::is_face_sturdy(ns, placement_direction) {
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
            if blocks::can_be_replaced(existing_state) {
                return true;
            }
        } else {
            return false;
        }
    }
    blocks::is_air(existing_state)
        || existing_name == block_name
        || (existing_name == "water" && blocks::fluid_state(existing_state).is_source())
}

fn multiface_can_spread_into<const N: usize>(
    block_name: &str,
    level: &FeatureRegion<N>,
    source_pos: Pos,
    spread_pos: (Pos, Direction),
) -> bool {
    let (pos, face) = spread_pos;
    let existing = level.get_block(pos.x, pos.y, pos.z);
    multiface_state_can_be_replaced(block_name, level, source_pos, pos, face, existing)
        && multiface_is_valid_state_for_placement(level, existing, pos, face)
}

fn multiface_get_spread_from_face_toward_direction<const N: usize>(
    block_name: &str,
    state: u16,
    level: &FeatureRegion<N>,
    pos: Pos,
    starting_face: Direction,
    spread_direction: Direction,
) -> Option<(Pos, Direction)> {
    if spread_direction.axis() == starting_face.axis() {
        return None;
    }
    let is_other = multiface_is_other_block_valid_as_source(block_name, state);
    if is_other
        || (multiface_has_face(state, starting_face)
            && !multiface_has_face(state, spread_direction))
    {
        for ty in multiface_spread_types(block_name) {
            let spread_pos = multiface_spread_type_pos(*ty, pos, spread_direction, starting_face);
            if multiface_can_spread_into(block_name, level, pos, spread_pos) {
                return Some(spread_pos);
            }
        }
    }
    None
}

#[allow(clippy::too_many_arguments)]
fn multiface_spread_from_face_toward_direction<const N: usize>(
    block_name: &str,
    state: u16,
    region: &mut FeatureRegion<N>,
    pos: Pos,
    from_face: Direction,
    spread_direction: Direction,
) -> bool {
    let spread = match multiface_get_spread_from_face_toward_direction(
        block_name,
        state,
        region,
        pos,
        from_face,
        spread_direction,
    ) {
        Some(s) => s,
        None => return false,
    };
    let (spread_pos, spread_face) = spread;
    let old_state = region.get_block(spread_pos.x, spread_pos.y, spread_pos.z);
    if let Some(new_state) =
        multiface_get_state_for_placement(block_name, old_state, region, spread_pos, spread_face)
    {
        region.mark_pos(spread_pos);
        region.set_block_pos(spread_pos, new_state);
        true
    } else {
        false
    }
}

fn multiface_spread_from_face_toward_random_direction<const N: usize>(
    block_name: &str,
    state: u16,
    region: &mut FeatureRegion<N>,
    pos: Pos,
    starting_face: Direction,
    random: &mut dyn RandomSource,
    post_process: bool,
) {
    let _ = post_process;
    let mut dirs = Vec::from(Direction::VALUES);
    tree::shuffle(&mut dirs, random);
    for spread_direction in dirs {
        if multiface_spread_from_face_toward_direction(
            block_name,
            state,
            region,
            pos,
            starting_face,
            spread_direction,
        ) {
            break;
        }
    }
}

fn place_vines<const N: usize>(region: &mut FeatureRegion<N>, origin: Pos) -> bool {
    if !region.is_empty_block(origin.x, origin.y, origin.z) {
        return false;
    }
    for direction in Direction::VALUES {
        if direction != Direction::Down {
            let neighbor = origin.relative(direction);
            let ns = region.get_block(neighbor.x, neighbor.y, neighbor.z);
            if blocks::can_attach_to(ns, direction.opposite()) {
                let mut state = blocks::default_state("vine");
                state = blocks::set_property_opt(state, vine_face_prop(direction), "true");
                region.set_block_pos(origin, state);
                return true;
            }
        }
    }
    false
}

fn vine_face_prop(d: Direction) -> &'static str {
    match d {
        Direction::Down => "down",
        Direction::Up => "up",
        Direction::North => "north",
        Direction::South => "south",
        Direction::West => "west",
        Direction::East => "east",
    }
}

fn place_underwater_magma<const N: usize>(
    floor_search_range: i32,
    placement_radius_around_floor: i32,
    placement_probability_per_valid_position: f32,
    region: &mut FeatureRegion<N>,
    random: &mut dyn RandomSource,
    origin: Pos,
) -> bool {
    if !(blocks::block_name(region.get_block(origin.x, origin.y, origin.z)) == "water") {
        return false;
    }
    let mut floor_y: Option<i32> = None;
    let mut mutable = origin;
    // scanDirection(DOWN)
    for _ in 1..floor_search_range {
        if blocks::block_name(region.get_block(mutable.x, mutable.y, mutable.z)) != "water" {
            break;
        }
        mutable.y -= 1;
    }
    if blocks::block_name(region.get_block(mutable.x, mutable.y, mutable.z)) != "water" {
        floor_y = Some(mutable.y);
    }
    let floor_y = match floor_y {
        Some(y) => y,
        None => return false,
    };
    let floor_pos = Pos::new(origin.x, floor_y, origin.z);
    let radius = placement_radius_around_floor;
    let min_x = floor_pos.x - radius;
    let max_x = floor_pos.x + radius;
    let min_y = floor_pos.y - radius;
    let max_y = floor_pos.y + radius;
    let min_z = floor_pos.z - radius;
    let max_z = floor_pos.z + radius;
    let mut placed = 0;
    for z in min_z..=max_z {
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                if random.next_float() < placement_probability_per_valid_position {
                    let pos = Pos::new(x, y, z);
                    if underwater_magma_is_valid(region, pos) {
                        region.set_block_pos(pos, blocks::default_state("magma_block"));
                        placed += 1;
                    }
                }
            }
        }
    }
    placed > 0
}

fn underwater_is_water_or_air(state: u16) -> bool {
    let n = blocks::block_name(state);
    n == "water" || blocks::is_air(state)
}

fn underwater_visible_from_outside<const N: usize>(
    region: &FeatureRegion<N>,
    pos: Pos,
    covered: Direction,
) -> bool {
    let state = region.get_block(pos.x, pos.y, pos.z);
    let _ = covered;
    !blocks::is_solid_render(state)
}

fn underwater_magma_is_valid<const N: usize>(region: &FeatureRegion<N>, pos: Pos) -> bool {
    let state = region.get_block(pos.x, pos.y, pos.z);
    if !underwater_is_water_or_air(state)
        && !underwater_visible_from_outside(region, pos.below(), Direction::Up)
    {
        for dir in Direction::HORIZONTAL {
            if underwater_visible_from_outside(region, pos.relative(dir), dir.opposite()) {
                return false;
            }
        }
        true
    } else {
        false
    }
}

/// `FillLayerFeature.place`: fills the 16x16 chunk column at `min_y + height`
/// with `state` wherever the current block is air.
pub(crate) fn place_fill_layer<const N: usize>(
    region: &mut FeatureRegion<N>,
    origin: Pos,
    height: i32,
    state: u16,
) -> bool {
    let y = region.min_y + height;
    for dx in 0..16 {
        for dz in 0..16 {
            let pos = Pos::new(origin.x + dx, y, origin.z + dz);
            if blocks::is_air(region.get_block(pos.x, pos.y, pos.z)) {
                region.set_block_pos(pos, state);
            }
        }
    }
    true
}

/// `VoidStartPlatformFeature.place`.
pub(crate) fn place_void_start_platform<const N: usize>(
    region: &mut FeatureRegion<N>,
    origin: Pos,
) -> bool {
    let current_cx = origin.x.div_euclid(16);
    let current_cz = origin.z.div_euclid(16);
    // PLATFORM_OFFSET = (8, 3, 8), PLATFORM_ORIGIN_CHUNK = chunk (0, 0)
    let distance = |xa: i32, za: i32, xb: i32, zb: i32| (xa - xb).abs().max((za - zb).abs());
    if distance(current_cx, current_cz, 0, 0) > 1 {
        return true;
    }
    let platform_y = origin.y + 3;
    let cobblestone = blocks::default_state("cobblestone");
    let stone = blocks::default_state("stone");
    let min_x = current_cx * 16;
    let max_x = min_x + 15;
    let min_z = current_cz * 16;
    let max_z = min_z + 15;
    for z in min_z..=max_z {
        for x in min_x..=max_x {
            if distance(8, 8, x, z) <= 16 {
                let pos = Pos::new(x, platform_y, z);
                let state = if x == 8 && z == 8 { cobblestone } else { stone };
                region.set_block_pos(pos, state);
            }
        }
    }
    true
}

fn place_freeze_top_layer<const N: usize>(
    region: &mut FeatureRegion<N>,
    origin: Pos,
    registry: &FeatureRegistry,
) -> bool {
    let snow_default = blocks::default_state("snow");
    let ice_state = blocks::default_state("ice");
    for dx in 0..16 {
        for dz in 0..16 {
            let x = origin.x + dx;
            let z = origin.z + dz;
            let y = region.get_height(HeightmapType::MotionBlocking, x, z);
            let top_pos = Pos::new(x, y, z);
            let below_pos = top_pos.below();
            let biome = region.get_biome(top_pos.x, top_pos.y, top_pos.z);
            if freeze_should_freeze(registry, region, biome, below_pos) {
                region.set_block_pos(below_pos, ice_state);
            }
            if freeze_should_snow(registry, region, biome, top_pos) {
                region.set_block_pos(top_pos, snow_default);
                let below_state = region.get_block(below_pos.x, below_pos.y, below_pos.z);
                if blocks::property(below_state, "snowy").is_some() {
                    let new_state = blocks::with_property(below_state, "snowy", "true");
                    region.set_block_pos(below_pos, new_state);
                }
            }
        }
    }
    true
}

fn freeze_should_freeze<const N: usize>(
    registry: &FeatureRegistry,
    region: &FeatureRegion<N>,
    biome: u16,
    pos: Pos,
) -> bool {
    let warm = !registry
        .climate
        .cold_enough_to_snow(biome, pos.x, pos.y, pos.z, region.sea_level);
    if warm {
        return false;
    }
    if region.is_inside_build_height(pos.y) {
        let state = region.get_block(pos.x, pos.y, pos.z);
        let fluid = blocks::fluid_state(state);
        if fluid.is_water() && fluid.is_source() && blocks::block_name(state) == "water" {
            return true;
        }
    }
    false
}

fn freeze_should_snow<const N: usize>(
    registry: &FeatureRegistry,
    region: &FeatureRegion<N>,
    biome: u16,
    pos: Pos,
) -> bool {
    let def = crate::biome::biome_def(biome);
    if !def.has_precipitation {
        return false;
    }
    let cold = registry
        .climate
        .cold_enough_to_snow(biome, pos.x, pos.y, pos.z, region.sea_level);
    if !cold {
        return false;
    }
    if region.is_inside_build_height(pos.y) {
        let state = region.get_block(pos.x, pos.y, pos.z);
        if (blocks::is_air(state) || blocks::block_name(state) == "snow")
            && region.can_survive(blocks::default_state("snow"), pos.x, pos.y, pos.z)
        {
            return true;
        }
    }
    false
}
