//! Surface material rules (`MaterialRule`), material conditions and surface
//! extension noise (badlands pillars / frozen ocean icebergs).

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use crate::biome::BiomeClimateNoises;
use crate::density::{DensityWorld, Volume};
use crate::generated::blocks::ids as block_ids;
use crate::generated::material::{MaterialCond, MaterialRule, RuleAnchor, CONDS, RULES};
use crate::generated::noise::NOISES;
use crate::math::{floor_mod_i32, mth_floor_f32, PositionalRandomFactory, RandomSource};
use crate::terrain::NoiseColumnData;

/// Finds a generated noise definition by resource path (without namespace).
fn noise_index(name: &str) -> u16 {
    NOISES
        .binary_search_by_key(&name, |n| n.name)
        .expect("noise definition present") as u16
}

/// Block column abstraction used by frozen ocean surface extension.
pub(crate) trait BlockColumnMut {
    fn get_block(&self, y: i32) -> u16;
    fn set_block(&mut self, y: i32, state: u16);
}

pub(crate) struct MaterialContext<'a> {
    density: &'a DensityWorld,
    biome_climate: &'a BiomeClimateNoises,
    random_factory: PositionalRandomFactory,
    ore_factory: PositionalRandomFactory,
    bedrock_floor_factory: PositionalRandomFactory,
    deepslate_factory: PositionalRandomFactory,
    surface_noise: u16,
    surface_secondary_noise: u16,
    clay_bands_offset_noise: u16,
    clay_bands: [u16; 192],
    badlands_pillar_noise: u16,
    badlands_pillar_roof_noise: u16,
    badlands_surface_noise: u16,
    iceberg_pillar_noise: u16,
    iceberg_pillar_roof_noise: u16,
    iceberg_surface_noise: u16,
    expected3d: Volume,
    preliminary_surface_buffer: Vec<f32>,
    density_prefills: BTreeMap<u32, Vec<f32>>,
    block_x: i32,
    block_z: i32,
    surface_gradient_x: i32,
    surface_gradient_z: i32,
    surface_depth: i32,
    surface_secondary: f64,
    min_surface_level: i32,
    block_y: i32,
    water_height: i32,
    stone_depth_below: i32,
    stone_depth_above: i32,
    biome: Option<u16>,
    sea_level: i32,
    possible_biomes: Vec<u16>,
    material_rule_root: u32,
}

impl<'a> MaterialContext<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn new(
        density: &'a DensityWorld,
        biome_climate: &'a BiomeClimateNoises,
        random_factory: PositionalRandomFactory,
        expected3d: Volume,
        chunk_min_x: i32,
        chunk_min_z: i32,
        possible_biomes: Vec<u16>,
        chunk_surface_level_root: u32,
        material_rule_root: u32,
    ) -> Self {
        let clay_bands = generate_clay_bands(&random_factory);
        let volume2d = Volume::new(16, 1, 16, chunk_min_x, 0, chunk_min_z);
        let preliminary_surface_buffer = density.sample_volume(chunk_surface_level_root, &volume2d);
        let ore_factory = random_factory
            .from_hash_of("minecraft:ore")
            .fork_positional();
        let bedrock_floor_factory = random_factory
            .from_hash_of("minecraft:bedrock_floor")
            .fork_positional();
        let deepslate_factory = random_factory
            .from_hash_of("minecraft:deepslate")
            .fork_positional();
        Self {
            density,
            biome_climate,
            random_factory,
            ore_factory,
            bedrock_floor_factory,
            deepslate_factory,
            surface_noise: noise_index("surface"),
            surface_secondary_noise: noise_index("surface_secondary"),
            clay_bands_offset_noise: noise_index("clay_bands_offset"),
            clay_bands,
            badlands_pillar_noise: noise_index("badlands_pillar"),
            badlands_pillar_roof_noise: noise_index("badlands_pillar_roof"),
            badlands_surface_noise: noise_index("badlands_surface"),
            iceberg_pillar_noise: noise_index("iceberg_pillar"),
            iceberg_pillar_roof_noise: noise_index("iceberg_pillar_roof"),
            iceberg_surface_noise: noise_index("iceberg_surface"),
            expected3d,
            preliminary_surface_buffer,
            density_prefills: BTreeMap::new(),
            block_x: 0,
            block_z: 0,
            surface_gradient_x: 0,
            surface_gradient_z: 0,
            surface_depth: 0,
            surface_secondary: 0.0,
            min_surface_level: 0,
            block_y: 0,
            water_height: i32::MIN,
            stone_depth_below: 0,
            stone_depth_above: 0,
            biome: None,
            sea_level: density.sea_level,
            possible_biomes,
            material_rule_root,
        }
    }

    fn resolve_anchor(&self, anchor: RuleAnchor) -> i32 {
        match anchor.kind {
            0 => anchor.value,
            1 => self.density.min_y + anchor.value,
            2 => (self.density.min_y + self.density.height - 1) - anchor.value,
            _ => self.sea_level + anchor.value,
        }
    }

    pub(crate) fn update_xz(
        &mut self,
        block_x: i32,
        block_z: i32,
        gradient_x: i32,
        gradient_z: i32,
    ) {
        self.block_x = block_x;
        self.block_z = block_z;
        self.surface_gradient_x = gradient_x;
        self.surface_gradient_z = gradient_z;
        let noise_value = self.density.noises[self.surface_noise as usize].get(
            block_x as f64,
            0.0,
            block_z as f64,
        );
        let base = noise_value * 2.75 + 3.0;
        let mut random = self.random_factory.at(block_x, 0, block_z);
        let jitter = random.next_double() * 0.25;
        self.surface_depth = (base as f64 + jitter) as i32;
        self.surface_secondary = self.density.noises[self.surface_secondary_noise as usize].get(
            block_x as f64,
            0.0,
            block_z as f64,
        ) as f64;
        let rel_x = block_x - (self.expected3d.min_x);
        let rel_z = block_z - (self.expected3d.min_z);
        let preliminary = self.preliminary_surface_buffer[(rel_z + rel_x * 16) as usize];
        self.min_surface_level = mth_floor_f32(preliminary) + self.surface_depth - 8;
    }

    pub(crate) fn update_y(
        &mut self,
        stone_depth_above: i32,
        stone_depth_below: i32,
        water_height: i32,
        block_y: i32,
    ) {
        self.biome = None;
        self.block_y = block_y;
        self.water_height = water_height;
        self.stone_depth_below = stone_depth_below;
        self.stone_depth_above = stone_depth_above;
    }

    pub(crate) fn min_surface_level(&self) -> i32 {
        self.min_surface_level
    }

    fn biome_at(&mut self, biome_fn: &mut dyn FnMut(i32, i32, i32) -> u16) -> u16 {
        if let Some(b) = self.biome {
            b
        } else {
            let b = biome_fn(self.block_x, self.block_y, self.block_z);
            self.biome = Some(b);
            b
        }
    }

    fn get_noise_xz(&mut self, noise_id: u16) -> f64 {
        self.density.noises[noise_id as usize].get(self.block_x as f64, 0.0, self.block_z as f64)
            as f64
    }

    fn get_noise_xyz(&mut self, noise_id: u16) -> f64 {
        self.density.noises[noise_id as usize].get(
            self.block_x as f64,
            self.block_y as f64,
            self.block_z as f64,
        ) as f64
    }

    fn get_band(&mut self, x: i32, y: i32, z: i32) -> u16 {
        let noise =
            self.density.noises[self.clay_bands_offset_noise as usize].get(x as f64, 0.0, z as f64);
        let v = noise * 4.0f32;
        let offset = libm::floorf(v + 0.5) as i32;
        let idx = (y + offset + 192) % 192;
        self.clay_bands[floor_mod_i32(idx, 192) as usize]
    }

    fn prefilled_density(&mut self, node: u32, x: i32, y: i32, z: i32) -> f32 {
        if !self.density_prefills.contains_key(&node) {
            let buf = self.density.sample_volume(node, &self.expected3d);
            self.density_prefills.insert(node, buf);
        }
        let rel_x = x - self.expected3d.min_x;
        let rel_y = y - self.expected3d.min_y;
        let rel_z = z - self.expected3d.min_z;
        if rel_x >= 0
            && rel_y >= 0
            && rel_z >= 0
            && rel_x < self.expected3d.size_x
            && rel_y < self.expected3d.size_y
            && rel_z < self.expected3d.size_z
        {
            let i = self.expected3d.index(rel_x, rel_y, rel_z);
            self.density_prefills[&node][i]
        } else {
            self.density.eval_get(node, x, y, z)
        }
    }

    fn eval_cond(&mut self, cond_idx: u32, biome_fn: &mut dyn FnMut(i32, i32, i32) -> u16) -> bool {
        let cond: MaterialCond = CONDS[cond_idx as usize];
        match cond.kind {
            0 => self.block_y >= self.min_surface_level,
            1 => {
                let any_possible = cond
                    .biomes
                    .iter()
                    .any(|b| self.possible_biomes.binary_search(b).is_ok());
                if !any_possible {
                    return false;
                }
                let all_match = self.possible_biomes.iter().all(|b| cond.biomes.contains(b));
                if all_match {
                    return true;
                }
                let b = self.biome_at(biome_fn);
                cond.biomes.contains(&b)
            }
            2 => self.surface_depth <= 0,
            3 => {
                let value = if cond.flag {
                    self.get_noise_xyz(cond.noise)
                } else {
                    self.get_noise_xz(cond.noise)
                };
                value >= cond.min && value <= cond.max
            }
            4 => !self.eval_cond(cond.a as u32, biome_fn),
            5 => self.surface_gradient_x <= -4 || self.surface_gradient_z >= 4,
            6 => {
                let ceiling = cond.flag;
                let stone_depth = if ceiling {
                    self.stone_depth_below
                } else {
                    self.stone_depth_above
                };
                let surface_depth = if cond.b != 0 { self.surface_depth } else { 0 };
                let secondary = if cond.c == 0 {
                    0
                } else {
                    crate::math::map_f64(self.surface_secondary, -1.0, 1.0, 0.0, cond.c as f64)
                        as i32
                };
                stone_depth <= 1 + cond.a + surface_depth + secondary
            }
            7 => {
                let b = self.biome_at(biome_fn);
                self.biome_climate.cold_enough_to_snow(
                    b,
                    self.block_x,
                    self.block_y,
                    self.block_z,
                    self.sea_level,
                )
            }
            8 => {
                let true_at = self.resolve_anchor(cond.anchor1);
                let false_at = self.resolve_anchor(cond.anchor2);
                if self.block_y <= true_at {
                    true
                } else if self.block_y >= false_at {
                    false
                } else {
                    let probability = crate::math::map_f64(
                        self.block_y as f64,
                        true_at as f64,
                        false_at as f64,
                        1.0,
                        0.0,
                    );
                    let factory = match cond.name {
                        "bedrock_floor" => self.bedrock_floor_factory,
                        "deepslate" => self.deepslate_factory,
                        other => self
                            .random_factory
                            .from_hash_of(&alloc::format!("minecraft:{other}"))
                            .fork_positional(),
                    };
                    let mut random = factory.at(self.block_x, self.block_y, self.block_z);
                    (random.next_float() as f64) < probability
                }
            }
            9 => {
                self.water_height == i32::MIN
                    || self.block_y + (if cond.flag { self.stone_depth_above } else { 0 })
                        >= self.water_height + cond.a + self.surface_depth * cond.b
            }
            10 => {
                let anchor_y = self.resolve_anchor(cond.anchor1);
                self.block_y + (if cond.flag { self.stone_depth_above } else { 0 })
                    >= anchor_y + self.surface_depth * cond.b
            }
            _ => false,
        }
    }

    fn try_apply(
        &mut self,
        rule_idx: u32,
        x: i32,
        y: i32,
        z: i32,
        biome_fn: &mut dyn FnMut(i32, i32, i32) -> u16,
    ) -> Option<u16> {
        match RULES[rule_idx as usize] {
            MaterialRule::Block(state) => Some(state),
            MaterialRule::Sequence(seq) => {
                for &r in seq {
                    if let Some(state) = self.try_apply(r, x, y, z, biome_fn) {
                        return Some(state);
                    }
                }
                None
            }
            MaterialRule::Condition { cond, then_run } => {
                if !self.eval_cond(cond, biome_fn) {
                    None
                } else {
                    self.try_apply(then_run, x, y, z, biome_fn)
                }
            }
            MaterialRule::Bandlands => Some(self.get_band(x, y, z)),
            MaterialRule::OreVein {
                ore,
                raw_ore,
                filler,
                raw_ore_chance,
                density,
                richness,
                filler_gap,
            } => {
                let density_value = self.prefilled_density(density, x, y, z);
                if density_value <= 0.0 {
                    return None;
                }
                let mut random = self.ore_factory.at(x, y, z);
                if random.next_float() > density_value {
                    return None;
                }
                let richness_value = self.prefilled_density(richness, x, y, z);
                if random.next_float() < richness_value
                    && self.prefilled_density(filler_gap, x, y, z) < 0.0
                {
                    if random.next_float() < raw_ore_chance {
                        Some(raw_ore)
                    } else {
                        Some(ore)
                    }
                } else {
                    Some(filler)
                }
            }
        }
    }

    pub(crate) fn apply_root(
        &mut self,
        x: i32,
        y: i32,
        z: i32,
        biome_fn: &mut dyn FnMut(i32, i32, i32) -> u16,
    ) -> Option<u16> {
        self.try_apply(self.material_rule_root, x, y, z, biome_fn)
    }

    // -----------------------------------------------------------------------
    // SurfaceExtensions
    // -----------------------------------------------------------------------

    pub(crate) fn extend_eroded_badlands(
        &mut self,
        column: &mut NoiseColumnData,
        block_x: i32,
        block_z: i32,
    ) {
        let surface_noise = self.density.noises[self.badlands_surface_noise as usize].get(
            block_x as f64,
            0.0,
            block_z as f64,
        );
        let pillar_noise = self.density.noises[self.badlands_pillar_noise as usize].get(
            block_x as f64 * 0.2,
            0.0,
            block_z as f64 * 0.2,
        );
        let pillar_buffer = libm::fabs((pillar_noise * 15.0f32) as f64);
        let pillar_buffer = f64::min(
            libm::fabs(surface_noise as f64 * 8.25),
            pillar_buffer as f64,
        );
        if pillar_buffer <= 0.0 {
            return;
        }
        let roof_noise = self.density.noises[self.badlands_pillar_roof_noise as usize].get(
            block_x as f64 * 0.75,
            0.0,
            block_z as f64 * 0.75,
        );
        let pillar_floor = libm::fabs(roof_noise as f64 * 1.5);
        let extension_top = 64.0
            + f64::min(
                pillar_buffer * pillar_buffer * 2.5,
                libm::ceil(pillar_floor * 50.0) + 24.0,
            );
        let start_block_y = (libm::floor(extension_top) as i32).min(column.max_block_y());
        if column.top_block_y() + 1 > start_block_y {
            return;
        }
        let mut y = start_block_y;
        while y >= column.min_block_y() {
            let block = column.get_block(y);
            if block == u16::MAX {
                break;
            }
            if block == block_ids::WATER {
                return;
            }
            y -= 1;
        }
        let mut y = start_block_y;
        while y >= column.min_block_y() && column.is_empty(y) {
            column.set_solid(y);
            y -= 1;
        }
    }

    pub(crate) fn extend_frozen_ocean<C: BlockColumnMut>(
        &mut self,
        min_surface_level: i32,
        biome_id: u16,
        column: &mut C,
        block_x: i32,
        block_z: i32,
        height: i32,
    ) {
        let surface_noise = self.density.noises[self.iceberg_surface_noise as usize].get(
            block_x as f64,
            0.0,
            block_z as f64,
        );
        let pillar_noise = self.density.noises[self.iceberg_pillar_noise as usize].get(
            block_x as f64 * 1.28,
            0.0,
            block_z as f64 * 1.28,
        );
        let iceberg = f64::min(
            libm::fabs(surface_noise as f64 * 8.25),
            (pillar_noise * 15.0f32) as f64,
        );
        if iceberg <= 1.8 {
            return;
        }
        let roof_noise = self.density.noises[self.iceberg_pillar_roof_noise as usize].get(
            block_x as f64 * 1.17,
            0.0,
            block_z as f64 * 1.17,
        );
        let iceberg_roof = libm::fabs(roof_noise as f64 * 1.5);
        let mut top = f64::min(
            iceberg * iceberg * 1.2,
            libm::ceil(iceberg_roof * 40.0) + 14.0,
        );
        if self.biome_climate.melt_iceberg_slightly(
            biome_id,
            block_x,
            self.sea_level,
            block_z,
            self.sea_level,
        ) {
            top -= 2.0;
        }
        if top <= 2.0 {
            return;
        }
        let extension_bottom = self.sea_level as f64 - top - 7.0;
        top += self.sea_level as f64;
        let extension_top = top;
        let mut random = self.random_factory.at(block_x, 0, block_z);
        let max_snow_depth = 2 + random.next_int_bound(4);
        let min_snow_height = self.sea_level + 18 + random.next_int_bound(10);
        let mut snow_depth = 0;
        let start_y = height.max(top as i32 + 1);
        let mut y = start_y;
        while y >= min_surface_level {
            let block = column.get_block(y);
            let condition = (block == block_ids::AIR
                && y < extension_top as i32
                && random.next_double() > 0.01)
                || (block == block_ids::WATER
                    && y as f64 > extension_bottom
                    && y < self.sea_level
                    && random.next_double() > 0.15);
            if condition {
                if snow_depth <= max_snow_depth && y > min_snow_height {
                    column.set_block(y, block_ids::SNOW_BLOCK);
                    snow_depth += 1;
                } else {
                    column.set_block(y, block_ids::PACKED_ICE);
                }
            }
            y -= 1;
        }
    }
}

fn generate_clay_bands(random_factory: &PositionalRandomFactory) -> [u16; 192] {
    let mut random = random_factory.from_hash_of("minecraft:clay_bands");
    let mut bands = [block_ids::TERRACOTTA; 192];
    let mut i = 0usize;
    while i < 192 {
        i += random.next_int_bound(5) as usize + 1;
        if i < 192 {
            bands[i] = block_ids::ORANGE_TERRACOTTA;
        }
        i += 1;
    }
    make_bands(&mut random, &mut bands, 1, block_ids::YELLOW_TERRACOTTA);
    make_bands(&mut random, &mut bands, 2, block_ids::BROWN_TERRACOTTA);
    make_bands(&mut random, &mut bands, 1, block_ids::RED_TERRACOTTA);
    let white_band_count = random.next_int_bound(7) + 9;
    let mut ix = 0;
    let mut start = 0i32;
    while ix < white_band_count && start < 192 {
        bands[start as usize] = block_ids::WHITE_TERRACOTTA;
        if start - 1 > 0 && random.next_bool() {
            bands[(start - 1) as usize] = block_ids::LIGHT_GRAY_TERRACOTTA;
        }
        if start + 1 < 192 && random.next_bool() {
            bands[(start + 1) as usize] = block_ids::LIGHT_GRAY_TERRACOTTA;
        }
        ix += 1;
        start += random.next_int_bound(16) + 4;
    }
    bands
}

fn make_bands(random: &mut impl RandomSource, bands: &mut [u16; 192], base_width: i32, state: u16) {
    let band_count = random.next_int_bound(10) + 6;
    for _ in 0..band_count {
        let width = base_width + random.next_int_bound(3);
        let start = random.next_int_bound(192);
        let mut p = 0;
        while start + p < 192 && p < width {
            bands[(start + p) as usize] = state;
            p += 1;
        }
    }
}
