//! Overworld terrain builder: noise-dense terrain, aquifers, carvers and
//! surface material rules (`ChunkStatus.TERRAIN`).

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use oxglt_core::chunk::Chunk;
use oxglt_util::{blockstate::BlockState, pos::BlockPos};

use crate::biome::{BiomeClimateNoises, BiomeParameters, BiomeZoom};
use crate::blocks;
use crate::carver::{AnchorContext, CarvingMask};
use crate::density::{end_roots, nether_roots, overworld_roots, DensityWorld, Volume};
use crate::generated::blocks::ids as block_ids;
use crate::generated::density::AQUIFER_ROOTS;
use crate::material::{BlockColumnMut, MaterialContext};
use crate::math::{
    clamp_f64, clamp_i32, clamped_map_f64, floor_div_i32, map_f64, mth_floor_f32,
    PositionalRandomFactory, RandomSource,
};
use crate::postprocess::PostProcessMarks;

/// Sentinel for `NoiseColumn.SOLID` (Java `null`).
const SOLID: u16 = u16::MAX;
const AIR: u16 = block_ids::AIR;
const WAY_BELOW_MIN_Y: i32 = -32512;

/// Biome noise data for one chunk (quart-resolution `NoiseBiomeChunk`).
#[derive(Clone)]
pub struct NoiseBiomeChunk {
    /// Index layout: local_y + (local_z + local_x * 4) * quart_height.
    pub data: Vec<u16>,
    pub(crate) min_quart_y: i32,
    pub(crate) quart_height: i32,
}

impl NoiseBiomeChunk {
    pub(crate) fn get_noise_biome(&self, quart_x: i32, quart_y: i32, quart_z: i32) -> u16 {
        let min_y = self.min_quart_y;
        let max_y = self.min_quart_y + self.quart_height - 1;
        let clamped_y = clamp_i32(quart_y, min_y, max_y);
        let local_x = quart_x & 3;
        let local_z = quart_z & 3;
        let local_y = clamped_y - min_y;
        let index = local_y + (local_z + local_x * 4) * self.quart_height;
        self.data[index as usize]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DimensionBiomeSource {
    Overworld,
    Nether,
    End,
}

/// Computes the nether/end biomes at a quart position (point sampling).
fn end_biome_at_quart(world: &DensityWorld, quart_x: i32, quart_y: i32, quart_z: i32) -> u16 {
    let block_x = quart_x * 4;
    let block_z = quart_z * 4;
    let chunk_x = block_x >> 4;
    let chunk_z = block_z >> 4;
    let the_end = crate::biome::biome_id_by_name("the_end").unwrap();
    let highlands = crate::biome::biome_id_by_name("end_highlands").unwrap();
    let midlands = crate::biome::biome_id_by_name("end_midlands").unwrap();
    let islands = crate::biome::biome_id_by_name("small_end_islands").unwrap();
    let barrens = crate::biome::biome_id_by_name("end_barrens").unwrap();
    let c = chunk_x as i64;
    let d = chunk_z as i64;
    if c.wrapping_mul(c).wrapping_add(d.wrapping_mul(d)) <= 4096 {
        return the_end;
    }
    let weird_block_x = (chunk_x * 2 + 1) * 8;
    let weird_block_z = (chunk_z * 2 + 1) * 8;
    let height_value = world.eval_get(
        end_roots::EROSION,
        weird_block_x,
        quart_y * 4,
        weird_block_z,
    );
    if height_value > 0.25 {
        highlands
    } else if height_value >= -0.0625 {
        midlands
    } else if height_value < -0.21875 {
        islands
    } else {
        barrens
    }
}

pub(crate) fn compute_biome_get_for(
    source: DimensionBiomeSource,
    world: &DensityWorld,
    params: &BiomeParameters,
    quart_x: i32,
    quart_y: i32,
    quart_z: i32,
) -> u16 {
    match source {
        DimensionBiomeSource::Overworld => compute_biome_get(
            world,
            params,
            quart_x * 4,
            clamp_i32(quart_y, -16, 79) * 4,
            quart_z * 4,
        ),
        DimensionBiomeSource::Nether => {
            let x = quart_x * 4;
            let y = quart_y * 4;
            let z = quart_z * 4;
            let target = crate::biome::climate_target(
                world.eval_get(nether_roots::TEMPERATURE, x, y, z),
                world.eval_get(nether_roots::VEGETATION, x, y, z),
                0.0,
                0.0,
                0.0,
                0.0,
            );
            params.find_biome(&target)
        }
        DimensionBiomeSource::End => end_biome_at_quart(world, quart_x, quart_y, quart_z),
    }
}

pub(crate) fn compute_noise_biome_chunk_for(
    source: DimensionBiomeSource,
    world: &DensityWorld,
    params: &BiomeParameters,
    chunk_x: i32,
    chunk_z: i32,
    chunk_min_y: i32,
    chunk_height: i32,
) -> NoiseBiomeChunk {
    let min_quart_y = chunk_min_y / 4;
    let quart_height = chunk_height / 4;
    let vol = Volume::with_steps(
        4,
        quart_height,
        4,
        chunk_x * 16,
        chunk_min_y,
        chunk_z * 16,
        4,
        4,
        4,
    );
    let mut data = vec![0u16; vol.size()];
    match source {
        DimensionBiomeSource::Overworld => {
            let temperature = world.sample_volume(overworld_roots::TEMPERATURE, &vol);
            let vegetation = world.sample_volume(overworld_roots::VEGETATION, &vol);
            let continents = world.sample_volume(overworld_roots::CONTINENTS, &vol);
            let erosion = world.sample_volume(overworld_roots::EROSION, &vol);
            let depth = world.sample_volume(overworld_roots::DEPTH, &vol);
            let ridges = world.sample_volume(overworld_roots::RIDGES, &vol);
            for i in 0..vol.size() {
                let target = crate::biome::climate_target(
                    temperature[i],
                    vegetation[i],
                    continents[i],
                    erosion[i],
                    depth[i],
                    ridges[i],
                );
                data[i] = params.find_biome(&target);
            }
        }
        DimensionBiomeSource::Nether => {
            let temperature = world.sample_volume(nether_roots::TEMPERATURE, &vol);
            let vegetation = world.sample_volume(nether_roots::VEGETATION, &vol);
            for i in 0..vol.size() {
                let target =
                    crate::biome::climate_target(temperature[i], vegetation[i], 0.0, 0.0, 0.0, 0.0);
                data[i] = params.find_biome(&target);
            }
        }
        DimensionBiomeSource::End => {
            for x in 0..4 {
                let qx = chunk_x * 4 + x;
                for z in 0..4 {
                    let qz = chunk_z * 4 + z;
                    let biome = end_biome_at_quart(world, qx, 0, qz);
                    for y in 0..quart_height {
                        data[vol.index(x, y, z)] = biome;
                    }
                }
            }
        }
    }
    NoiseBiomeChunk {
        data,
        min_quart_y,
        quart_height,
    }
}

pub(crate) fn compute_noise_biome_chunk(
    world: &DensityWorld,
    params: &BiomeParameters,
    chunk_x: i32,
    chunk_z: i32,
) -> NoiseBiomeChunk {
    compute_noise_biome_chunk_for(
        DimensionBiomeSource::Overworld,
        world,
        params,
        chunk_x,
        chunk_z,
        -64,
        384,
    )
}

/// Computes the `Climate.Sampler.sample` biome with point (Get) sampling,
/// used by the carver biome lookup in vanilla.
pub(crate) fn compute_biome_get(
    world: &DensityWorld,
    params: &BiomeParameters,
    block_x: i32,
    block_y: i32,
    block_z: i32,
) -> u16 {
    let target = crate::biome::climate_target(
        world.eval_get(overworld_roots::TEMPERATURE, block_x, block_y, block_z),
        world.eval_get(overworld_roots::VEGETATION, block_x, block_y, block_z),
        world.eval_get(overworld_roots::CONTINENTS, block_x, block_y, block_z),
        world.eval_get(overworld_roots::EROSION, block_x, block_y, block_z),
        world.eval_get(overworld_roots::DEPTH, block_x, block_y, block_z),
        world.eval_get(overworld_roots::RIDGES, block_x, block_y, block_z),
    );
    params.find_biome(&target)
}

/// Resolves a global quart biome through the cached per-chunk noise biome
/// chunks (`makeNoiseBiomeResolver` with neighbor chunks).
pub(crate) fn resolve_noise_biome(
    world: &DensityWorld,
    params: &BiomeParameters,
    cache: &mut BTreeMap<oxglt_util::pos::ChunkPos, NoiseBiomeChunk>,
    quart_x: i32,
    quart_y: i32,
    quart_z: i32,
) -> u16 {
    resolve_noise_biome_for(
        DimensionBiomeSource::Overworld,
        world,
        params,
        cache,
        quart_x,
        quart_y,
        quart_z,
        -64,
        384,
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_noise_biome_for(
    source: DimensionBiomeSource,
    world: &DensityWorld,
    params: &BiomeParameters,
    cache: &mut BTreeMap<oxglt_util::pos::ChunkPos, NoiseBiomeChunk>,
    quart_x: i32,
    quart_y: i32,
    quart_z: i32,
    chunk_min_y: i32,
    chunk_height: i32,
) -> u16 {
    let chunk_x = quart_x >> 2;
    let chunk_z = quart_z >> 2;
    let pos = oxglt_util::pos::ChunkPos::new(chunk_x, chunk_z);
    cache.entry(pos).or_insert_with(|| {
        compute_noise_biome_chunk_for(
            source,
            world,
            params,
            chunk_x,
            chunk_z,
            chunk_min_y,
            chunk_height,
        )
    });
    cache[&pos].get_noise_biome(quart_x, quart_y, quart_z)
}

// ---------------------------------------------------------------------------
// Noise column
// ---------------------------------------------------------------------------

pub(crate) struct NoiseColumnData {
    min_y: i32,
    blocks: Vec<u16>,
    fluid_updates: Vec<bool>,
    top_index_y: i32,
    surface_gradient_x: i32,
    surface_gradient_z: i32,
}

#[allow(dead_code)]
impl NoiseColumnData {
    pub(crate) fn min_block_y(&self) -> i32 {
        self.min_y
    }
    pub(crate) fn max_block_y(&self) -> i32 {
        self.min_y + self.blocks.len() as i32 - 1
    }
    fn block_y(&self, index_y: i32) -> i32 {
        self.min_y + index_y
    }
    fn top_index_y(&self) -> i32 {
        self.top_index_y
    }
    pub(crate) fn top_block_y(&self) -> i32 {
        self.min_y + self.top_index_y
    }

    fn find_top_solid_block_y(&self) -> i32 {
        let mut index_y = self.top_index_y;
        while index_y >= 0 {
            if self.blocks[index_y as usize] == SOLID {
                return self.min_y + index_y;
            }
            index_y -= 1;
        }
        self.min_y - 1
    }
    pub(crate) fn get_block(&self, block_y: i32) -> u16 {
        let idx = block_y - self.min_y;
        if idx >= 0 && (idx as usize) < self.blocks.len() {
            self.blocks[idx as usize]
        } else {
            AIR
        }
    }
    fn get_block_for_index(&self, index_y: i32) -> u16 {
        self.blocks[index_y as usize]
    }
    pub(crate) fn is_solid(&self, block_y: i32) -> bool {
        self.get_block(block_y) == SOLID
    }
    pub(crate) fn is_empty(&self, block_y: i32) -> bool {
        self.get_block(block_y) == AIR
    }
    fn set_non_empty_block(&mut self, block_y: i32, block: u16) {
        let idx = (block_y - self.min_y) as usize;
        self.blocks[idx] = block;
        self.top_index_y = self.top_index_y.max(idx as i32);
    }
    pub(crate) fn set_solid(&mut self, block_y: i32) {
        self.set_non_empty_block(block_y, SOLID);
    }
    pub(crate) fn set_fluid(&mut self, block_y: i32, block: u16) {
        self.set_non_empty_block(block_y, block);
    }
    fn schedule_fluid_update_for_index(&self, index_y: i32) -> bool {
        self.fluid_updates[index_y as usize]
    }
    fn get_ceiling_below_index(&self, index_y: i32) -> i32 {
        let mut probe = index_y - 1;
        while probe >= 0 {
            if self.blocks[probe as usize] != SOLID {
                return probe + 1;
            }
            probe -= 1;
        }
        WAY_BELOW_MIN_Y
    }
    fn surface_gradient_x(&self) -> i32 {
        self.surface_gradient_x
    }
    fn surface_gradient_z(&self) -> i32 {
        self.surface_gradient_z
    }
}

// ---------------------------------------------------------------------------
// Aquifer
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct FluidStatus {
    fluid_level: i32,
    fluid_type: u16,
}

impl FluidStatus {
    fn at(&self, block_y: i32) -> u16 {
        if block_y < self.fluid_level {
            self.fluid_type
        } else {
            AIR
        }
    }
}

struct Aquifer {
    world: *const DensityWorld,
    barrier_noise: u32,
    fluid_level_floodedness_noise: u32,
    fluid_level_spread_noise: u32,
    lava_noise: u32,
    exclusion: u32,
    surface_level: u32,
    positional_random_factory: PositionalRandomFactory,
    aquifer_cache: Vec<Option<FluidStatus>>,
    aquifer_location_cache: Vec<Option<(i32, i32, i32)>>,
    surface_level_cache: BTreeMap<u64, i32>,
    should_schedule_fluid_update: bool,
    skip_sampling_above_y: i32,
    min_grid_x: i32,
    min_grid_y: i32,
    min_grid_z: i32,
    grid_size_x: i32,
    grid_size_z: i32,
    sea_level: i32,
    disabled_fluid: Option<u16>,
}

const SURFACE_SAMPLING_OFFSETS_IN_CHUNKS: [(i32, i32); 13] = [
    (0, 0),
    (-2, -1),
    (-1, -1),
    (0, -1),
    (1, -1),
    (-3, 0),
    (-2, 0),
    (-1, 0),
    (1, 0),
    (-2, 1),
    (-1, 1),
    (0, 1),
    (1, 1),
];

impl Aquifer {
    fn new(
        world: &DensityWorld,
        positional_random_factory: PositionalRandomFactory,
        volume: &Volume,
    ) -> Self {
        let min_grid_x = (volume.min_x - 5) >> 4;
        let max_grid_x = ((volume.max_block_x() - 5) >> 4) + 1;
        let grid_size_x = max_grid_x - min_grid_x + 1;
        let min_grid_y = floor_div_i32(volume.min_y + 1, 12) - 1;
        let max_grid_y = floor_div_i32(volume.max_block_y() + 1, 12) + 1;
        let grid_size_y = max_grid_y - min_grid_y + 1;
        let min_grid_z = (volume.min_z - 5) >> 4;
        let max_grid_z = ((volume.max_block_z() - 5) >> 4) + 1;
        let grid_size_z = max_grid_z - min_grid_z + 1;
        let total = (grid_size_x * grid_size_y * grid_size_z) as usize;
        let mut aquifer = Self {
            world: world as *const DensityWorld,
            barrier_noise: AQUIFER_ROOTS[0] as u32,
            fluid_level_floodedness_noise: AQUIFER_ROOTS[1] as u32,
            fluid_level_spread_noise: AQUIFER_ROOTS[2] as u32,
            lava_noise: AQUIFER_ROOTS[3] as u32,
            exclusion: AQUIFER_ROOTS[4] as u32,
            surface_level: AQUIFER_ROOTS[5] as u32,
            positional_random_factory,
            aquifer_cache: vec![None; total],
            aquifer_location_cache: vec![None; total],
            surface_level_cache: BTreeMap::new(),
            should_schedule_fluid_update: false,
            skip_sampling_above_y: 0,
            min_grid_x,
            min_grid_y,
            min_grid_z,
            grid_size_x,
            grid_size_z,
            sea_level: world.sea_level,
            disabled_fluid: None,
        };
        let min_block_x = min_grid_x * 16;
        let min_block_z = min_grid_z * 16;
        let max_block_x = max_grid_x * 16 + 9;
        let max_block_z = max_grid_z * 16 + 9;
        let max_surface =
            aquifer.max_surface_level(min_block_x, min_block_z, max_block_x, max_block_z);
        let max_adjusted = max_surface + 8;
        let skip_grid_y = floor_div_i32(max_adjusted + 12, 12) + 1;
        aquifer.skip_sampling_above_y = skip_grid_y * 12 + 11 - 1;
        aquifer
    }

    fn new_disabled(world: &DensityWorld, default_fluid: u16) -> Self {
        Self {
            world: world as *const DensityWorld,
            barrier_noise: 0,
            fluid_level_floodedness_noise: 0,
            fluid_level_spread_noise: 0,
            lava_noise: 0,
            exclusion: 0,
            surface_level: 0,
            positional_random_factory: PositionalRandomFactory::Legacy { seed: 0 },
            aquifer_cache: Vec::new(),
            aquifer_location_cache: Vec::new(),
            surface_level_cache: BTreeMap::new(),
            should_schedule_fluid_update: false,
            skip_sampling_above_y: 0,
            min_grid_x: 0,
            min_grid_y: 0,
            min_grid_z: 0,
            grid_size_x: 0,
            grid_size_z: 0,
            sea_level: world.sea_level,
            disabled_fluid: Some(default_fluid),
        }
    }

    #[inline]
    fn world(&self) -> &DensityWorld {
        unsafe { &*self.world }
    }

    fn get_index(&self, grid_x: i32, grid_y: i32, grid_z: i32) -> usize {
        let x = grid_x - self.min_grid_x;
        let y = grid_y - self.min_grid_y;
        let z = grid_z - self.min_grid_z;
        ((y * self.grid_size_z + z) * self.grid_size_x + x) as usize
    }

    fn surface_level(&mut self, block_x: i32, block_z: i32) -> i32 {
        let quantized_x = (block_x >> 2) << 2;
        let quantized_z = (block_z >> 2) << 2;
        let key = (quantized_x as u32 as u64) | ((quantized_z as u32 as u64) << 32);
        if let Some(&v) = self.surface_level_cache.get(&key) {
            return v;
        }
        let v =
            mth_floor_f32(
                self.world()
                    .eval_get(self.surface_level, quantized_x, 0, quantized_z),
            );
        self.surface_level_cache.insert(key, v);
        v
    }

    fn max_surface_level(
        &mut self,
        min_block_x: i32,
        min_block_z: i32,
        max_block_x: i32,
        max_block_z: i32,
    ) -> i32 {
        let min_quart_x = min_block_x >> 2;
        let max_quart_x = max_block_x >> 2;
        let min_quart_z = min_block_z >> 2;
        let max_quart_z = max_block_z >> 2;
        let volume = Volume::with_steps(
            max_quart_x - min_quart_x + 1,
            1,
            max_quart_z - min_quart_z + 1,
            min_quart_x << 2,
            0,
            min_quart_z << 2,
            4,
            1,
            4,
        );
        let buffer = self.world().sample_volume(self.surface_level, &volume);
        let mut max_y = i32::MIN;
        for x in 0..volume.size_x {
            for z in 0..volume.size_z {
                let surface = mth_floor_f32(buffer[volume.index(x, 0, z)]);
                let bx = volume.block_x(x);
                let bz = volume.block_z(z);
                let key = (bx as u32 as u64) | ((bz as u32 as u64) << 32);
                self.surface_level_cache.insert(key, surface);
                if surface > max_y {
                    max_y = surface;
                }
            }
        }
        max_y
    }

    fn global_fluid(&self, _x: i32, y: i32, _z: i32) -> FluidStatus {
        if y < core::cmp::min(-54, self.sea_level) {
            FluidStatus {
                fluid_level: -54,
                fluid_type: block_ids::LAVA,
            }
        } else {
            FluidStatus {
                fluid_level: self.sea_level,
                fluid_type: block_ids::WATER,
            }
        }
    }

    fn compute_fluid(&mut self, x: i32, y: i32, z: i32) -> FluidStatus {
        let global_fluid = self.global_fluid(x, y, z);
        let mut lowest_surface = i32::MAX;
        let top_of_cell = y + 12;
        let bottom_of_cell = y - 12;
        let mut center_under_fluid = false;
        for (ox, oz) in SURFACE_SAMPLING_OFFSETS_IN_CHUNKS {
            let sample_x = x + ox * 16;
            let sample_z = z + oz * 16;
            let surface_level = self.surface_level(sample_x, sample_z);
            let adjusted_surface = surface_level + 8;
            let start = ox == 0 && oz == 0;
            if start && bottom_of_cell > adjusted_surface {
                return global_fluid;
            }
            let pokes_above = top_of_cell > adjusted_surface;
            if pokes_above || start {
                let fluid_at_surface = self.global_fluid(sample_x, adjusted_surface, sample_z);
                if fluid_at_surface.at(adjusted_surface) != AIR {
                    if start {
                        center_under_fluid = true;
                    }
                    if pokes_above {
                        return fluid_at_surface;
                    }
                }
            }
            lowest_surface = lowest_surface.min(surface_level);
        }
        let fluid_surface =
            self.compute_surface_level(x, y, z, global_fluid, lowest_surface, center_under_fluid);
        let fluid_type = self.compute_fluid_type(x, y, z, global_fluid, fluid_surface);
        FluidStatus {
            fluid_level: fluid_surface,
            fluid_type,
        }
    }

    fn compute_surface_level(
        &mut self,
        x: i32,
        y: i32,
        z: i32,
        global_fluid: FluidStatus,
        lowest_surface: i32,
        center_under_fluid: bool,
    ) -> i32 {
        let (partially, fully);
        if self.world().eval_get(self.exclusion, x, y, z) as f64 > 0.0 {
            partially = -1.0;
            fully = -1.0;
        } else {
            let distance_below = (lowest_surface + 8) - y;
            let flooded_factor = if center_under_fluid {
                clamped_map_f64(distance_below as f64, 0.0, 64.0, 1.0, 0.0)
            } else {
                0.0
            };
            let floodedness_noise = clamp_f64(
                self.world()
                    .eval_get(self.fluid_level_floodedness_noise, x, y, z) as f64,
                -1.0,
                1.0,
            );
            let fully_threshold = map_f64(flooded_factor, 1.0, 0.0, -0.3, 0.8);
            let partial_threshold = map_f64(flooded_factor, 1.0, 0.0, -0.8, 0.4);
            partially = floodedness_noise - partial_threshold;
            fully = floodedness_noise - fully_threshold;
        }
        if fully > 0.0 {
            global_fluid.fluid_level
        } else if partially > 0.0 {
            self.compute_randomized_fluid_surface_level(x, y, z, lowest_surface)
        } else {
            WAY_BELOW_MIN_Y
        }
    }

    fn compute_randomized_fluid_surface_level(
        &mut self,
        x: i32,
        y: i32,
        z: i32,
        lowest_surface: i32,
    ) -> i32 {
        let cell_x = floor_div_i32(x, 16);
        let cell_y = floor_div_i32(y, 40);
        let cell_z = floor_div_i32(z, 16);
        let cell_middle_y = cell_y * 40 + 20;
        let spread = self
            .world()
            .eval_get(self.fluid_level_spread_noise, cell_x, cell_y, cell_z)
            * 10.0f32;
        let quantized = crate::math::quantize_f64(spread as f64, 3);
        let target = cell_middle_y + quantized;
        lowest_surface.min(target)
    }

    fn compute_fluid_type(
        &mut self,
        x: i32,
        y: i32,
        z: i32,
        global_fluid: FluidStatus,
        fluid_surface: i32,
    ) -> u16 {
        let mut fluid_type = global_fluid.fluid_type;
        if fluid_surface <= -10
            && fluid_surface != WAY_BELOW_MIN_Y
            && global_fluid.fluid_type != block_ids::LAVA
        {
            let cell_x = floor_div_i32(x, 64);
            let cell_y = floor_div_i32(y, 40);
            let cell_z = floor_div_i32(z, 64);
            let lava_noise =
                self.world()
                    .eval_get(self.lava_noise, cell_x, cell_y, cell_z) as f64;
            if lava_noise.abs() > 0.3 {
                fluid_type = block_ids::LAVA;
            }
        }
        fluid_type
    }

    fn get_location(&mut self, index: usize) -> (i32, i32, i32) {
        if let Some(loc) = self.aquifer_location_cache[index] {
            return loc;
        }
        // Derive grid coordinates from index: (y * grid_size_z + z)*grid_size_x + x
        let gx = (index as i32 % self.grid_size_x) + self.min_grid_x;
        let rem = index as i32 / self.grid_size_x;
        let gz = (rem % self.grid_size_z) + self.min_grid_z;
        let gy = (rem / self.grid_size_z) + self.min_grid_y;
        let mut random = self.positional_random_factory.at(gx, gy, gz);
        let loc = (
            (gx << 4) + random.next_int_bound(10),
            gy * 12 + random.next_int_bound(9),
            (gz << 4) + random.next_int_bound(10),
        );
        self.aquifer_location_cache[index] = Some(loc);
        loc
    }

    fn get_aquifer_status(&mut self, index: usize) -> FluidStatus {
        if let Some(status) = self.aquifer_cache[index] {
            return status;
        }
        let (x, y, z) = self.get_location(index);
        let status = self.compute_fluid(x, y, z);
        self.aquifer_cache[index] = Some(status);
        status
    }

    fn similarity(dist1: i32, dist2: i32) -> f64 {
        1.0 - (dist2 as f64 - dist1 as f64) / 25.0
    }

    #[allow(clippy::too_many_arguments, clippy::neg_cmp_op_on_partial_ord)]
    fn calculate_pressure(
        &mut self,
        block_x: i32,
        block_y: i32,
        block_z: i32,
        barrier_noise_value: &mut f64,
        status1: FluidStatus,
        status2: FluidStatus,
    ) -> f64 {
        let type1 = status1.at(block_y);
        let type2 = status2.at(block_y);
        let lava_water_pair = (type1 == block_ids::LAVA && type2 == block_ids::WATER)
            || (type1 == block_ids::WATER && type2 == block_ids::LAVA);
        if !lava_water_pair {
            let fluid_y_diff = (status1.fluid_level - status2.fluid_level).wrapping_abs();
            if fluid_y_diff == 0 {
                return 0.0;
            }
            let average_fluid_y =
                0.5 * (status1.fluid_level.wrapping_add(status2.fluid_level)) as f64;
            let how_far = block_y as f64 + 0.5 - average_fluid_y;
            let base_value = fluid_y_diff as f64 / 2.0;
            let distance_from_edge = base_value - how_far.abs();
            let gradient;
            if how_far > 0.0 {
                let center = distance_from_edge;
                if center > 0.0 {
                    gradient = center / 1.5;
                } else {
                    gradient = center / 2.5;
                }
            } else {
                let center = 3.0 + distance_from_edge;
                if center > 0.0 {
                    gradient = center / 3.0;
                } else {
                    gradient = center / 10.0;
                }
            }
            let noise_value;
            if !(gradient < -2.0) && !(gradient > 2.0) {
                if barrier_noise_value.is_nan() {
                    let v = self
                        .world()
                        .eval_get(self.barrier_noise, block_x, block_y, block_z)
                        as f64;
                    *barrier_noise_value = v;
                    noise_value = v;
                } else {
                    noise_value = *barrier_noise_value;
                }
            } else {
                noise_value = 0.0;
            }
            2.0 * (noise_value + gradient)
        } else {
            2.0
        }
    }

    fn compute_substance(&mut self, block_x: i32, block_y: i32, block_z: i32, density: f64) -> u16 {
        if let Some(fluid) = self.disabled_fluid {
            self.should_schedule_fluid_update = false;
            if density > 0.0 {
                return SOLID;
            }
            if block_y < core::cmp::min(-54, self.sea_level) {
                return if block_y < -54 { block_ids::LAVA } else { AIR };
            }
            return if block_y < self.sea_level { fluid } else { AIR };
        }
        if density > 0.0 {
            self.should_schedule_fluid_update = false;
            return SOLID;
        }
        let global_fluid = self.global_fluid(block_x, block_y, block_z);
        if block_y > self.skip_sampling_above_y {
            self.should_schedule_fluid_update = false;
            return global_fluid.at(block_y);
        }
        if global_fluid.at(block_y) == block_ids::LAVA {
            self.should_schedule_fluid_update = false;
            return block_ids::LAVA;
        }
        let x_anchor = (block_x - 5) >> 4;
        let y_anchor = floor_div_i32(block_y + 1, 12);
        let z_anchor = (block_z - 5) >> 4;
        let mut dist1 = i32::MAX;
        let mut dist2 = i32::MAX;
        let mut dist3 = i32::MAX;
        let mut dist4 = i32::MAX;
        let mut closest1 = 0usize;
        let mut closest2 = 0usize;
        let mut closest3 = 0usize;
        let mut closest4 = 0usize;
        for x1 in 0..=1 {
            for y1 in -1..=1 {
                for z1 in 0..=1 {
                    let grid_x = x_anchor + x1;
                    let grid_y = y_anchor + y1;
                    let grid_z = z_anchor + z1;
                    let index = self.get_index(grid_x, grid_y, grid_z);
                    let (lx, ly, lz) = self.get_location(index);
                    let dx = lx - block_x;
                    let dy = ly - block_y;
                    let dz = lz - block_z;
                    let new_dist = dx * dx + dy * dy + dz * dz;
                    if dist1 >= new_dist {
                        closest4 = closest3;
                        closest3 = closest2;
                        closest2 = closest1;
                        closest1 = index;
                        dist4 = dist3;
                        dist3 = dist2;
                        dist2 = dist1;
                        dist1 = new_dist;
                    } else if dist2 >= new_dist {
                        closest4 = closest3;
                        closest3 = closest2;
                        closest2 = index;
                        dist4 = dist3;
                        dist3 = dist2;
                        dist2 = new_dist;
                    } else if dist3 >= new_dist {
                        closest4 = closest3;
                        closest3 = index;
                        dist4 = dist3;
                        dist3 = new_dist;
                    } else if dist4 >= new_dist {
                        closest4 = index;
                        dist4 = new_dist;
                    }
                }
            }
        }
        let status1 = self.get_aquifer_status(closest1);
        let similarity12 = Self::similarity(dist1, dist2);
        let fluid_state = status1.at(block_y);
        let actual_fluid_state = fluid_state;
        if similarity12 <= 0.0 {
            if similarity12 >= -0.76 {
                let status2 = self.get_aquifer_status(closest2);
                self.should_schedule_fluid_update = status1 != status2;
            } else {
                self.should_schedule_fluid_update = false;
            }
            return actual_fluid_state;
        }
        if fluid_state == block_ids::WATER
            && self
                .global_fluid(block_x, block_y - 1, block_z)
                .at(block_y - 1)
                == block_ids::LAVA
        {
            self.should_schedule_fluid_update = true;
            return actual_fluid_state;
        }
        let mut barrier_value = f64::NAN;
        let status2 = self.get_aquifer_status(closest2);
        let barrier12 = similarity12
            * self.calculate_pressure(
                block_x,
                block_y,
                block_z,
                &mut barrier_value,
                status1,
                status2,
            );
        if density + barrier12 > 0.0 {
            self.should_schedule_fluid_update = false;
            return SOLID;
        }
        let status3 = self.get_aquifer_status(closest3);
        let similarity13 = Self::similarity(dist1, dist3);
        if similarity13 > 0.0 {
            let barrier13 = similarity12
                * similarity13
                * self.calculate_pressure(
                    block_x,
                    block_y,
                    block_z,
                    &mut barrier_value,
                    status1,
                    status3,
                );
            if density + barrier13 > 0.0 {
                self.should_schedule_fluid_update = false;
                return SOLID;
            }
        }
        let similarity23 = Self::similarity(dist2, dist3);
        if similarity23 > 0.0 {
            let barrier23 = similarity12
                * similarity23
                * self.calculate_pressure(
                    block_x,
                    block_y,
                    block_z,
                    &mut barrier_value,
                    status2,
                    status3,
                );
            if density + barrier23 > 0.0 {
                self.should_schedule_fluid_update = false;
                return SOLID;
            }
        }
        let may_flow12 = status1 != status2;
        let may_flow23 = similarity23 >= -0.76 && status2 != status3;
        let may_flow13 = similarity13 >= -0.76 && status1 != status3;
        if !may_flow12 && !may_flow23 && !may_flow13 {
            let status4 = self.get_aquifer_status(closest4);
            self.should_schedule_fluid_update = similarity13 >= -0.76
                && Self::similarity(dist1, dist4) >= -0.76
                && status1 != status4;
        } else {
            self.should_schedule_fluid_update = true;
        }
        actual_fluid_state
    }

    fn should_schedule_fluid_update(&self) -> bool {
        self.should_schedule_fluid_update
    }
}

// ---------------------------------------------------------------------------
// Terrain building
// ---------------------------------------------------------------------------

struct ChunkColumnMut<'a, const N: usize> {
    chunk: &'a mut Chunk<N>,
    min_x: i32,
    min_z: i32,
    local_x: i32,
    local_z: i32,
    mask: Option<&'a CarvingMask>,
}

impl<const N: usize> BlockColumnMut for ChunkColumnMut<'_, N> {
    fn get_block(&self, y: i32) -> u16 {
        let pos = BlockPos::new(self.min_x + self.local_x, y, self.min_z + self.local_z);
        self.chunk
            .get_block_state(pos)
            .map(|s| s.raw())
            .unwrap_or(AIR)
    }

    fn set_block(&mut self, y: i32, state: u16) {
        if self
            .mask
            .map(|mask| mask.is_carved(self.local_x, y, self.local_z))
            .unwrap_or(false)
        {
            return;
        }
        let pos = BlockPos::new(self.min_x + self.local_x, y, self.min_z + self.local_z);
        let _ = self.chunk.set_block_state(pos, BlockState::new(state));
    }
}

#[allow(clippy::too_many_arguments)]
fn set_block<const N: usize>(
    chunk: &mut Chunk<N>,
    min_x: i32,
    min_z: i32,
    local_x: i32,
    block_y: i32,
    local_z: i32,
    state: u16,
) {
    let pos = BlockPos::new(min_x + local_x, block_y, min_z + local_z);
    chunk.set_block_state(pos, BlockState::new(state));
}

#[allow(clippy::too_many_arguments)]
fn prepare_column(
    min_x: i32,
    min_z: i32,
    volume: &Volume,
    x: i32,
    z: i32,
    density_buffer: &[f32],
    column_max_ys: &[i32],
    aquifer: &mut Aquifer,
) -> NoiseColumnData {
    let max_y = column_max_ys[(x + z * volume.size_x) as usize];
    let mut blocks = vec![AIR; volume.size_y as usize];
    let mut fluid_updates = vec![false; volume.size_y as usize];
    if max_y >= 0 {
        let block_x = min_x + x;
        let block_z = min_z + z;
        for (y, density_index) in (0..=max_y).zip(volume.index(x, 0, z)..) {
            let block_y = volume.block_y(y);
            let density = density_buffer[density_index] as f64;
            let noise_block = aquifer.compute_substance(block_x, block_y, block_z, density);
            if noise_block != AIR {
                blocks[y as usize] = noise_block;
                if noise_block != SOLID && aquifer.should_schedule_fluid_update() {
                    fluid_updates[y as usize] = true;
                }
            }
        }
    }
    let gradient_x = column_max_ys[((x + 1).min(volume.size_x - 1) + z * volume.size_x) as usize]
        - column_max_ys[((x - 1).max(0) + z * volume.size_x) as usize];
    let gradient_z = column_max_ys[(x + (z + 1).min(volume.size_z - 1) * volume.size_x) as usize]
        - column_max_ys[(x + (z - 1).max(0) * volume.size_x) as usize];
    NoiseColumnData {
        min_y: volume.min_y,
        blocks,
        fluid_updates,
        top_index_y: max_y,
        surface_gradient_x: gradient_x,
        surface_gradient_z: gradient_z,
    }
}

/// Computes `NoiseBasedChunkGenerator.getBaseColumn(x,z)` without surface
/// rules or carvers for the given dimension settings.
fn build_base_column_for(
    world: &DensityWorld,
    aquifer_random_factory: PositionalRandomFactory,
    settings: &TerrainSettings,
    block_x: i32,
    block_z: i32,
) -> NoiseColumnData {
    let volume = Volume::new(1, world.height, 1, block_x, world.min_y, block_z);
    let density_buffer = world.sample_volume(settings.final_density, &volume);
    let mut aquifer = if settings.aquifers {
        Aquifer::new(world, aquifer_random_factory, &volume)
    } else {
        Aquifer::new_disabled(world, settings.default_fluid)
    };
    let mut index = volume.index(0, volume.size_y - 1, 0);
    let mut max_y = -1i32;
    for y in (0..volume.size_y).rev() {
        let block_y = volume.block_y(y);
        let density = density_buffer[index] as f64;
        index = index.wrapping_sub(1);
        let noise_block = aquifer.compute_substance(block_x, block_y, block_z, density);
        if noise_block != AIR {
            max_y = y;
            break;
        }
    }
    let column_max_ys = [max_y];
    prepare_column(
        block_x,
        block_z,
        &volume,
        0,
        0,
        &density_buffer,
        &column_max_ys,
        &mut aquifer,
    )
}

fn build_base_column(
    world: &DensityWorld,
    aquifer_random_factory: PositionalRandomFactory,
    block_x: i32,
    block_z: i32,
) -> NoiseColumnData {
    build_base_column_for(
        world,
        aquifer_random_factory,
        &TerrainSettings::overworld(),
        block_x,
        block_z,
    )
}

pub(crate) fn base_column_heights(
    world: &DensityWorld,
    aquifer_random_factory: PositionalRandomFactory,
    block_x: i32,
    block_z: i32,
) -> (i32, i32) {
    let column = build_base_column(world, aquifer_random_factory, block_x, block_z);
    (column.top_block_y(), column.find_top_solid_block_y())
}

pub(crate) fn base_column_heights_for(
    world: &DensityWorld,
    aquifer_random_factory: PositionalRandomFactory,
    settings: &TerrainSettings,
    block_x: i32,
    block_z: i32,
) -> (i32, i32) {
    let column = build_base_column_for(world, aquifer_random_factory, settings, block_x, block_z);
    (column.top_block_y(), column.find_top_solid_block_y())
}

/// Returns flags indexed by `y - min_y`: 0 = air, 1 = solid, 2 = fluid/non-air.
pub(crate) fn base_column_flags(
    world: &DensityWorld,
    aquifer_random_factory: PositionalRandomFactory,
    block_x: i32,
    block_z: i32,
) -> Vec<u8> {
    base_column_flags_for(
        world,
        aquifer_random_factory,
        &TerrainSettings::overworld(),
        block_x,
        block_z,
    )
}

pub(crate) fn base_column_flags_for(
    world: &DensityWorld,
    aquifer_random_factory: PositionalRandomFactory,
    settings: &TerrainSettings,
    block_x: i32,
    block_z: i32,
) -> Vec<u8> {
    let column = build_base_column_for(world, aquifer_random_factory, settings, block_x, block_z);
    let mut out = vec![0u8; world.height as usize];
    for y_index in 0..world.height {
        let block = column.get_block_for_index(y_index);
        out[y_index as usize] = if block == AIR {
            0
        } else if block == SOLID {
            1
        } else {
            2
        };
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn fill_column<const N: usize>(
    chunk: &mut Chunk<N>,
    material: &mut MaterialContext,
    aquifer: &mut Aquifer,
    column: &NoiseColumnData,
    block_x: i32,
    block_z: i32,
    local_x: i32,
    local_z: i32,
    mask: Option<&CarvingMask>,
    biome_fn: &mut dyn FnMut(i32, i32, i32) -> u16,
    marks: &mut PostProcessMarks<N>,
) {
    let min_x = block_x - local_x;
    let min_z = block_z - local_z;
    let min_build_y = chunk.min_y();
    let max_build_y = chunk.max_y();
    material.update_xz(
        block_x,
        block_z,
        column.surface_gradient_x(),
        column.surface_gradient_z(),
    );
    let mut solid_above_depth = 0i32;
    let mut fluid_height = i32::MIN;
    let mut next_ceiling_y = i32::MAX;
    let mut carved_top_block = false;
    let mut y_index = column.top_index_y();
    while y_index >= 0 {
        let block_y = column.block_y(y_index);
        let in_range = block_y >= min_build_y && block_y <= max_build_y;
        let carved = mask
            .map(|m| m.is_carved(local_x, block_y, local_z))
            .unwrap_or(false);
        let noise_block = column.get_block_for_index(y_index);
        if noise_block == AIR {
            solid_above_depth = 0;
            fluid_height = i32::MIN;
            carved_top_block &= carved;
        } else if noise_block != SOLID {
            if fluid_height == i32::MIN {
                fluid_height = block_y + 1;
            }
            if in_range {
                set_block(chunk, min_x, min_z, local_x, block_y, local_z, noise_block);
                if column.schedule_fluid_update_for_index(y_index) {
                    marks.mark_local(local_x, block_y, local_z, min_build_y);
                }
            }
            carved_top_block &= carved;
        } else {
            if y_index <= next_ceiling_y {
                next_ceiling_y = column.get_ceiling_below_index(y_index);
            }
            solid_above_depth += 1;
            if in_range {
                let solid_below_depth = y_index - next_ceiling_y + 1;
                material.update_y(solid_above_depth, solid_below_depth, fluid_height, block_y);
                let mut block = material.apply_root(block_x, block_y, block_z, biome_fn);
                if carved && (block.is_none() || block != Some(block_ids::BEDROCK)) {
                    let aquifer_block = aquifer.compute_substance(block_x, block_y, block_z, 0.0);
                    if aquifer_block == AIR {
                        carved_top_block |= solid_above_depth == 1;
                        y_index -= 1;
                        continue;
                    }
                    if aquifer_block != SOLID {
                        carved_top_block |= solid_above_depth == 1;
                        set_block(
                            chunk,
                            min_x,
                            min_z,
                            local_x,
                            block_y,
                            local_z,
                            aquifer_block,
                        );
                        if aquifer.should_schedule_fluid_update() {
                            marks.mark_local(local_x, block_y, local_z, min_build_y);
                        }
                        y_index -= 1;
                        continue;
                    }
                }
                if carved_top_block {
                    if block == Some(block_ids::DIRT) {
                        material.update_y(1, solid_below_depth, fluid_height, block_y);
                        block = material.apply_root(block_x, block_y, block_z, biome_fn);
                    }
                    carved_top_block = false;
                }
                if let Some(state) = block {
                    set_block(chunk, min_x, min_z, local_x, block_y, local_z, state);
                    if !blocks::fluid_state(state).is_empty() {
                        marks.mark_local(local_x, block_y, local_z, min_build_y);
                    }
                }
            }
        }
        y_index -= 1;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CarverKind {
    None,
    Overworld,
    Nether,
}

#[derive(Clone, Copy)]
pub struct TerrainSettings {
    biome_source: DimensionBiomeSource,
    final_density: u32,
    chunk_surface_level: u32,
    material_rule: u32,
    carvers: CarverKind,
    aquifers: bool,
    default_fluid: u16,
    pub(crate) chunk_min_y: i32,
    pub(crate) chunk_height: i32,
}

impl TerrainSettings {
    fn overworld() -> Self {
        Self {
            biome_source: DimensionBiomeSource::Overworld,
            final_density: overworld_roots::FINAL_DENSITY,
            chunk_surface_level: overworld_roots::CHUNK_SURFACE_LEVEL,
            material_rule: crate::generated::material::OVERWORLD_RULE as u32,
            carvers: CarverKind::Overworld,
            aquifers: true,
            default_fluid: block_ids::WATER,
            chunk_min_y: -64,
            chunk_height: 384,
        }
    }

    pub(crate) fn nether() -> Self {
        Self {
            biome_source: DimensionBiomeSource::Nether,
            final_density: nether_roots::FINAL_DENSITY,
            chunk_surface_level: nether_roots::CHUNK_SURFACE_LEVEL,
            material_rule: crate::generated::material::NETHER_RULE as u32,
            carvers: CarverKind::Nether,
            aquifers: false,
            default_fluid: block_ids::LAVA,
            chunk_min_y: 0,
            chunk_height: 256,
        }
    }

    pub(crate) fn end() -> Self {
        Self {
            biome_source: DimensionBiomeSource::End,
            final_density: end_roots::FINAL_DENSITY,
            chunk_surface_level: end_roots::CHUNK_SURFACE_LEVEL,
            material_rule: crate::generated::material::END_RULE as u32,
            carvers: CarverKind::None,
            aquifers: false,
            default_fluid: block_ids::AIR,
            chunk_min_y: 0,
            chunk_height: 256,
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_noise_terrain<const N: usize>(
    world: &DensityWorld,
    params: &BiomeParameters,
    biome_climate: &BiomeClimateNoises,
    main_random_factory: PositionalRandomFactory,
    aquifer_random_factory: PositionalRandomFactory,
    world_seed: i64,
    chunk_x: i32,
    chunk_z: i32,
    chunk: &mut Chunk<N>,
    biome_cache: &mut BTreeMap<oxglt_util::pos::ChunkPos, NoiseBiomeChunk>,
    marks: &mut PostProcessMarks<N>,
    settings: &TerrainSettings,
) {
    let volume = Volume::new(
        16,
        world.height,
        16,
        chunk_x * 16,
        world.min_y,
        chunk_z * 16,
    );
    let density_buffer = world.sample_volume(settings.final_density, &volume);
    let mut aquifer = if settings.aquifers {
        Aquifer::new(world, aquifer_random_factory, &volume)
    } else {
        Aquifer::new_disabled(world, settings.default_fluid)
    };
    let mut column_max_ys = vec![-1i32; 16 * 16];
    for z in 0..16 {
        for x in 0..16 {
            let block_x = volume.block_x(x);
            let block_z = volume.block_z(z);
            let mut index = volume.index(x, volume.size_y - 1, z);
            let mut max_y = -1i32;
            for y in (0..volume.size_y).rev() {
                let block_y = volume.block_y(y);
                let density = density_buffer[index] as f64;
                index = index.wrapping_sub(1);
                let noise_block = aquifer.compute_substance(block_x, block_y, block_z, density);
                if noise_block != AIR {
                    max_y = y;
                    break;
                }
            }
            column_max_ys[(x + z * 16) as usize] = max_y;
        }
    }
    let max_column = column_max_ys.iter().copied().max().unwrap_or(-1);
    let max_block_y = volume.block_y(max_column);
    let expected_size_y = (max_block_y - volume.min_y + 1).max(1);
    let expected3d = Volume::new(
        16,
        expected_size_y,
        16,
        chunk_x * 16,
        volume.min_y,
        chunk_z * 16,
    );
    let mut possible_set = alloc::collections::BTreeSet::new();
    for dx in -1..=1 {
        for dz in -1..=1 {
            let pos = oxglt_util::pos::ChunkPos::new(chunk_x + dx, chunk_z + dz);
            biome_cache.entry(pos).or_insert_with(|| {
                compute_noise_biome_chunk_for(
                    settings.biome_source,
                    world,
                    params,
                    chunk_x + dx,
                    chunk_z + dz,
                    settings.chunk_min_y,
                    settings.chunk_height,
                )
            });
            for &b in &biome_cache[&pos].data {
                possible_set.insert(b);
            }
        }
    }
    let possible_biomes: Vec<u16> = possible_set.into_iter().collect();
    let mut material = MaterialContext::new(
        world,
        biome_climate,
        main_random_factory,
        expected3d,
        chunk_x * 16,
        chunk_z * 16,
        possible_biomes,
        settings.chunk_surface_level,
        settings.material_rule,
    );
    let anchor_context = AnchorContext {
        min_y: world.min_y,
        height: world.height.min(settings.chunk_height),
        sea_level: world.sea_level,
    };
    let carving_mask = match settings.carvers {
        CarverKind::None => None,
        CarverKind::Overworld => crate::carver::generate_carving_mask_for(
            world_seed,
            chunk_x,
            chunk_z,
            anchor_context,
            settings.chunk_min_y,
            settings.chunk_height,
            &[
                crate::generated::carvers::CAVE,
                crate::generated::carvers::CAVE_EXTRA,
                crate::generated::carvers::CANYON,
            ],
        ),
        CarverKind::Nether => crate::carver::generate_carving_mask_for(
            world_seed,
            chunk_x,
            chunk_z,
            anchor_context,
            settings.chunk_min_y,
            settings.chunk_height,
            &[crate::generated::carvers::NETHER_CAVE],
        ),
    };
    let zoom = BiomeZoom::new_with_bounds(
        chunk_x,
        chunk_z,
        world_seed,
        settings.chunk_min_y,
        settings.chunk_height,
    );
    let mask_ref = carving_mask.as_ref();
    let max_build_y = settings.chunk_min_y + settings.chunk_height - 1;
    for x in 0..16 {
        let block_x = volume.block_x(x);
        for z in 0..16 {
            let block_z = volume.block_z(z);
            let column = prepare_column(
                chunk_x * 16,
                chunk_z * 16,
                &volume,
                x,
                z,
                &density_buffer,
                &column_max_ys,
                &mut aquifer,
            );
            let initial_height = column.top_block_y() + 1;
            let clamped_initial = clamp_i32(initial_height, settings.chunk_min_y, max_build_y);
            let surface_biome = zoom.get_biome(block_x, clamped_initial, block_z, |qx, qy, qz| {
                resolve_noise_biome_for(
                    settings.biome_source,
                    world,
                    params,
                    biome_cache,
                    qx,
                    qy,
                    qz,
                    settings.chunk_min_y,
                    settings.chunk_height,
                )
            });
            let mut eroded_column = column;
            if settings.biome_source == DimensionBiomeSource::Overworld
                && surface_biome == crate::generated::biomes::ids::ERODED_BADLANDS
            {
                material.extend_eroded_badlands(&mut eroded_column, block_x, block_z);
            }
            {
                let mut biome_fn = |bx: i32, by: i32, bz: i32| {
                    let clamped_y = clamp_i32(by, settings.chunk_min_y, max_build_y);
                    zoom.get_biome(bx, clamped_y, bz, |qx, qy, qz| {
                        resolve_noise_biome_for(
                            settings.biome_source,
                            world,
                            params,
                            biome_cache,
                            qx,
                            qy,
                            qz,
                            settings.chunk_min_y,
                            settings.chunk_height,
                        )
                    })
                };
                fill_column(
                    chunk,
                    &mut material,
                    &mut aquifer,
                    &eroded_column,
                    block_x,
                    block_z,
                    x,
                    z,
                    mask_ref,
                    &mut biome_fn,
                    marks,
                );
            }
            if settings.biome_source == DimensionBiomeSource::Overworld
                && (surface_biome == crate::generated::biomes::ids::FROZEN_OCEAN
                    || surface_biome == crate::generated::biomes::ids::DEEP_FROZEN_OCEAN)
            {
                let min_surface = material.min_surface_level();
                let mut column_mut = ChunkColumnMut {
                    chunk,
                    min_x: chunk_x * 16,
                    min_z: chunk_z * 16,
                    local_x: x,
                    local_z: z,
                    mask: mask_ref,
                };
                material.extend_frozen_ocean(
                    min_surface,
                    surface_biome,
                    &mut column_mut,
                    block_x,
                    block_z,
                    initial_height,
                );
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn build_overworld_terrain(
    world: &DensityWorld,
    params: &BiomeParameters,
    biome_climate: &BiomeClimateNoises,
    main_random_factory: PositionalRandomFactory,
    aquifer_random_factory: PositionalRandomFactory,
    world_seed: i64,
    chunk_x: i32,
    chunk_z: i32,
    chunk: &mut Chunk<24>,
    biome_cache: &mut BTreeMap<oxglt_util::pos::ChunkPos, NoiseBiomeChunk>,
    marks: &mut PostProcessMarks<24>,
) {
    build_noise_terrain(
        world,
        params,
        biome_climate,
        main_random_factory,
        aquifer_random_factory,
        world_seed,
        chunk_x,
        chunk_z,
        chunk,
        biome_cache,
        marks,
        &TerrainSettings::overworld(),
    );
}
