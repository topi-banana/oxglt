//! Worldgen trait and the vanilla overworld generator.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;

use oxglt_core::chunk::Chunk;
use oxglt_util::pos::ChunkPos;

use crate::biome::{BiomeClimateNoises, BiomeParameters, BiomeZoom};
use crate::density::DensityWorld;
use crate::feature::config::FeatureRegistry;
use crate::feature::features::place_placed_feature;
use crate::feature::region::{decoration_random, BiomeResolverChunk, FeatureRegion, Pos};
use crate::math::{clamp_i32, PositionalRandomFactory, RandomSource, XoroshiroRandom};
use crate::postprocess::{run_post_processing, PostProcessMarks};
use crate::structure::bbox::BBox;
use crate::structure::beardifier::Beardifier;
use crate::structure::piece::PostProcessContext;
use crate::structure::placement::StructurePlacement;
use crate::structure::registry::StructureRegistry;
use crate::structure::structures::{try_generate_set_start, StructureStart};
use crate::structure::world::StructureWorld;
use crate::terrain::{build_overworld_terrain, resolve_noise_biome, NoiseBiomeChunk};

/// Vanilla overworld vertical dimensions.
const OVERWORLD_SECTIONS: usize = 24;
const OVERWORLD_MIN_Y: i32 = -64;
const OVERWORLD_HEIGHT: i32 = 384;
const OVERWORLD_SEA_LEVEL: i32 = 63;

/// Generation phases in vanilla `ChunkStatus` order. `PERF` is not part of the
/// game; stages are grouped exactly as the vanilla terrain pipeline:
/// noise biomes (quart data), biomes (zoomed block biomes), terrain (noise,
/// aquifers, carvers and surface rules), and features.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GenerationPhase {
    StructureStarts = 0,
    StructureReferences = 1,
    NoiseBiomes = 2,
    Biomes = 3,
    Terrain = 4,
    Features = 5,
    Full = 6,
}

impl GenerationPhase {
    pub(crate) const ALL: [GenerationPhase; 6] = [
        GenerationPhase::StructureStarts,
        GenerationPhase::StructureReferences,
        GenerationPhase::NoiseBiomes,
        GenerationPhase::Biomes,
        GenerationPhase::Terrain,
        GenerationPhase::Features,
    ];
}

/// Trait for world generators. Generators own or expose a cache (via
/// [`WorldGenerator::Cache`]) so cross-chunk state (biome noise, island
/// caches, feature caches, ...) survives calls.
///
/// A generator can be used phase by phase: generate a chunk through
/// [`GenerationPhase::Biomes`], pass that chunk into the next call and
/// generate it through [`GenerationPhase::Terrain`], etc.
pub trait WorldGenerator<const N: usize> {
    type Cache;

    fn cache(&self) -> &Self::Cache;
    fn cache_mut(&mut self) -> &mut Self::Cache;
    fn min_y(&self) -> i32;

    /// Execute exactly one phase on `chunk`.
    fn generate_phase(&mut self, pos: ChunkPos, phase: GenerationPhase, chunk: &mut Chunk<N>);

    /// Generate a fresh chunk up to and including `phase`.
    fn gen_until(&mut self, chunk_x: i32, chunk_z: i32, phase: GenerationPhase) -> Chunk<N> {
        let mut chunk = Chunk::with_min_y(self.min_y());
        let pos = ChunkPos::new(chunk_x, chunk_z);
        for p in GenerationPhase::ALL {
            if p > phase {
                break;
            }
            self.generate_phase(pos, p, &mut chunk);
        }
        chunk
    }

    /// Continue a chunk that was already generated through earlier phases.
    /// Runs all phases up to `phase` if `chunk` is still empty; in practice
    /// callers pass a chunk produced by an earlier `gen_until`/phase method and
    /// this runs the requested phase (terrain/features) deterministically.
    fn gen_chunk_until(
        &mut self,
        chunk_x: i32,
        chunk_z: i32,
        phase: GenerationPhase,
        mut chunk: Chunk<N>,
    ) -> Chunk<N> {
        let pos = ChunkPos::new(chunk_x, chunk_z);
        for p in GenerationPhase::ALL {
            if p > phase {
                break;
            }
            self.generate_phase(pos, p, &mut chunk);
        }
        chunk
    }

    fn gen_noise_biomes(&mut self, chunk_x: i32, chunk_z: i32) -> Chunk<N> {
        let mut chunk = Chunk::with_min_y(self.min_y());
        self.generate_phase(
            ChunkPos::new(chunk_x, chunk_z),
            GenerationPhase::NoiseBiomes,
            &mut chunk,
        );
        chunk
    }

    fn gen_biomes(&mut self, chunk_x: i32, chunk_z: i32, mut chunk: Chunk<N>) -> Chunk<N> {
        self.generate_phase(
            ChunkPos::new(chunk_x, chunk_z),
            GenerationPhase::Biomes,
            &mut chunk,
        );
        chunk
    }

    fn gen_terrain(&mut self, chunk_x: i32, chunk_z: i32, mut chunk: Chunk<N>) -> Chunk<N> {
        self.generate_phase(
            ChunkPos::new(chunk_x, chunk_z),
            GenerationPhase::Terrain,
            &mut chunk,
        );
        chunk
    }

    fn gen_features(&mut self, chunk_x: i32, chunk_z: i32, mut chunk: Chunk<N>) -> Chunk<N> {
        self.generate_phase(
            ChunkPos::new(chunk_x, chunk_z),
            GenerationPhase::Features,
            &mut chunk,
        );
        chunk
    }

    /// Full generation (`ChunkStatus.FULL` equivalent for terrain).
    fn gen(&mut self, chunk_x: i32, chunk_z: i32) -> Chunk<N> {
        self.gen_until(chunk_x, chunk_z, GenerationPhase::Full)
    }

    /// Alias for [`WorldGenerator::gen`].
    fn generate(&mut self, chunk_x: i32, chunk_z: i32) -> Chunk<N> {
        self.gen(chunk_x, chunk_z)
    }
}

/// Cached terrain chunk together with its vanilla post-processing marks.
pub struct TerrainEntry {
    chunk: Chunk<OVERWORLD_SECTIONS>,
    marks: PostProcessMarks<OVERWORLD_SECTIONS>,
}

/// Cached per-world generator state. All state here is deterministic from the
/// seed and safe to reuse across chunk generation calls.
#[allow(dead_code)]
pub struct OverworldCache {
    seed: i64,
    density: DensityWorld,
    biome_params: BiomeParameters,
    biome_climate: BiomeClimateNoises,
    main_random_factory: PositionalRandomFactory,
    aquifer_random_factory: PositionalRandomFactory,
    noise_biomes: BTreeMap<ChunkPos, NoiseBiomeChunk>,
    feature_registry: Option<FeatureRegistry>,
    feature_terrain: BTreeMap<ChunkPos, TerrainEntry>,
    terrain_marks: BTreeMap<ChunkPos, PostProcessMarks<OVERWORLD_SECTIONS>>,
    biome_resolvers: BTreeMap<ChunkPos, BiomeResolverChunk>,
    biome_palettes: BTreeMap<ChunkPos, alloc::vec::Vec<u16>>,
    base_columns: BTreeMap<(i32, i32), (i32, i32)>,
    structure_starts: BTreeMap<(i32, i32), Vec<Rc<StructureStart>>>,
    structure_references: BTreeMap<(i32, i32), Vec<Rc<StructureStart>>>,
    stronghold_rings: Option<Vec<(i32, i32)>>,
    possible_biomes: Option<Vec<u16>>,
}

struct GeneratorStructureWorld<'a> {
    density: &'a crate::density::DensityWorld,
    biome_params: &'a BiomeParameters,
    biome_climate: &'a BiomeClimateNoises,
    aquifer_random_factory: PositionalRandomFactory,
    noise_biomes: &'a mut BTreeMap<ChunkPos, NoiseBiomeChunk>,
    base_columns: &'a mut BTreeMap<(i32, i32), (i32, i32)>,
}

impl<'a> StructureWorld for GeneratorStructureWorld<'a> {
    fn min_y(&self) -> i32 {
        OVERWORLD_MIN_Y
    }
    fn height(&self) -> i32 {
        OVERWORLD_HEIGHT
    }
    fn sea_level(&self) -> i32 {
        OVERWORLD_SEA_LEVEL
    }
    fn first_free_height(
        &mut self,
        x: i32,
        z: i32,
        heightmap: crate::feature::region::HeightmapType,
    ) -> i32 {
        let (top, solid) = self.base_column_heights(x, z);
        match heightmap {
            crate::feature::region::HeightmapType::WorldSurfaceWg
            | crate::feature::region::HeightmapType::WorldSurface => top + 1,
            _ => solid + 1,
        }
    }
    fn base_column_heights(&mut self, x: i32, z: i32) -> (i32, i32) {
        if let Some(v) = self.base_columns.get(&(x, z)) {
            return *v;
        }
        let v =
            crate::terrain::base_column_heights(self.density, self.aquifer_random_factory, x, z);
        self.base_columns.insert((x, z), v);
        v
    }
    fn noise_biome(&mut self, quart_x: i32, quart_y: i32, quart_z: i32) -> u16 {
        let qy = clamp_i32(quart_y, -16, 79);
        let _ = &mut self.noise_biomes;
        crate::terrain::compute_biome_get(
            self.density,
            self.biome_params,
            quart_x * 4,
            qy * 4,
            quart_z * 4,
        )
    }
    fn biomes_within(&mut self, x: i32, y: i32, z: i32, radius: i32) -> Vec<u16> {
        let x0 = (x - radius) >> 2;
        let y0 = (y - radius) >> 2;
        let z0 = (z - radius) >> 2;
        let x1 = (x + radius) >> 2;
        let y1 = (y + radius) >> 2;
        let z1 = (z + radius) >> 2;
        let mut set = BTreeSet::new();
        for qz in z0..=z1 {
            for qx in x0..=x1 {
                for qy in y0..=y1 {
                    set.insert(self.noise_biome(qx, qy, qz));
                }
            }
        }
        set.into_iter().collect()
    }
    fn base_column_flags(&mut self, x: i32, z: i32) -> Vec<u8> {
        let _ = &mut self.noise_biomes;
        crate::terrain::base_column_flags(self.density, self.aquifer_random_factory, x, z)
    }
    fn cold_enough_to_snow(&mut self, biome: u16, x: i32, y: i32, z: i32, sea_level: i32) -> bool {
        self.biome_climate
            .cold_enough_to_snow(biome, x, y, z, sea_level)
    }
}

pub(crate) fn possible_set(
    set: &crate::structure::registry::StructureSetDef,
    registry: &StructureRegistry,
    possible: &[u16],
) -> bool {
    set.structures.iter().any(|(name, _)| {
        registry
            .structures_by_name
            .get(name)
            .map(|s| s.biomes.iter().any(|b| possible.contains(b)))
            .unwrap_or(false)
    })
}

fn ensure_structure_starts_in_cache(
    registry: &StructureRegistry,
    cache: &mut OverworldCache,
    seed: i64,
    cx: i32,
    cz: i32,
) {
    if cache.structure_starts.contains_key(&(cx, cz)) {
        return;
    }
    if cache.possible_biomes.is_none() {
        cache.possible_biomes = Some(cache.biome_params.possible_biomes());
    }
    let possible = cache.possible_biomes.clone().unwrap();
    let rings = cache.stronghold_rings.clone();
    let mut starts = Vec::new();
    {
        let OverworldCache {
            density,
            biome_params,
            biome_climate,
            aquifer_random_factory,
            noise_biomes,
            base_columns,
            ..
        } = &mut *cache;
        let mut world = GeneratorStructureWorld {
            density,
            biome_params,
            biome_climate,
            aquifer_random_factory: *aquifer_random_factory,
            noise_biomes,
            base_columns,
        };
        for set in &registry.sets {
            if !possible_set(set, registry, &possible) {
                continue;
            }
            if !set
                .placement
                .is_structure_chunk(registry, seed, cx, cz, rings.as_ref())
            {
                continue;
            }
            if let Some(start) = try_generate_set_start(registry, set, &mut world, seed, cx, cz) {
                starts.push(Rc::new(start));
            }
        }
    }
    cache.structure_starts.insert((cx, cz), starts);
}

fn fastutil_mix_long(x: i64) -> i64 {
    let mut h = x.wrapping_mul(-7046029254386353131i64);
    h ^= ((h as u64) >> 32) as i64;
    h ^= ((h as u64) >> 16) as i64;
    h
}

fn fastutil_array_size(expected: usize) -> usize {
    let ratio = (expected * 4).div_ceil(3);
    let mut n = 2usize;
    while n < ratio {
        n <<= 1;
    }
    n
}

fn fastutil_max_fill(n: usize) -> usize {
    (n * 3).div_ceil(4).min(n - 1)
}

fn fastutil_set_order(keys_in_order: &[i64]) -> Vec<i64> {
    let mut contains_null = false;
    let mut n = fastutil_array_size(16);
    let mut table = vec![0i64; n + 1];
    let mut size = 0usize;
    let mut max_fill = fastutil_max_fill(n);
    let insert = |table: &mut [i64], n: usize, k: i64| {
        let mask = n - 1;
        let mut pos = (fastutil_mix_long(k) as u32 as usize) & mask;
        while table[pos] != 0 {
            pos = (pos + 1) & mask;
        }
        table[pos] = k;
    };
    for &k in keys_in_order {
        if k == 0 {
            if contains_null {
                continue;
            }
            contains_null = true;
        } else {
            let mask = n - 1;
            let mut pos = (fastutil_mix_long(k) as u32 as usize) & mask;
            let mut dup = false;
            while table[pos] != 0 {
                if table[pos] == k {
                    dup = true;
                    break;
                }
                pos = (pos + 1) & mask;
            }
            if dup {
                continue;
            }
            table[pos] = k;
        }
        let old_size = size;
        size += 1;
        if old_size >= max_fill {
            let new_n = fastutil_array_size(size + 1);
            let mut new_table = vec![0i64; new_n + 1];
            let real_size = if contains_null { size - 1 } else { size };
            let mut i = n;
            let mut j = real_size;
            while j > 0 {
                j -= 1;
                loop {
                    i -= 1;
                    if table[i] != 0 {
                        break;
                    }
                }
                insert(&mut new_table, new_n, table[i]);
            }
            n = new_n;
            max_fill = fastutil_max_fill(n);
            table = new_table;
        }
    }
    let mut out = Vec::with_capacity(size);
    if contains_null {
        out.push(0);
    }
    for i in (0..n).rev() {
        if table[i] != 0 {
            out.push(table[i]);
        }
    }
    out
}

pub(crate) fn build_structure_references(
    starts_map: &BTreeMap<(i32, i32), Vec<Rc<StructureStart>>>,
    cx: i32,
    cz: i32,
) -> Vec<Rc<StructureStart>> {
    let min_x = cx * 16;
    let min_z = cz * 16;
    let max_x = min_x + 15;
    let max_z = min_z + 15;
    let mut groups: alloc::collections::BTreeMap<
        alloc::string::String,
        Vec<(i64, Rc<StructureStart>)>,
    > = alloc::collections::BTreeMap::new();
    for sx in (cx - 8)..=(cx + 8) {
        for sz in (cz - 8)..=(cz + 8) {
            if let Some(starts) = starts_map.get(&(sx, sz)) {
                for start in starts {
                    if start
                        .bounding_box()
                        .intersects_xz(min_x, min_z, max_x, max_z)
                    {
                        let key = ((sx as i64) & 0xffff_ffff) | (((sz as i64) & 0xffff_ffff) << 32);
                        groups
                            .entry(start.structure.name.clone())
                            .or_default()
                            .push((key, start.clone()));
                    }
                }
            }
        }
    }
    let mut refs = Vec::new();
    for (_name, entries) in groups {
        let keys: Vec<i64> = entries.iter().map(|(k, _)| *k).collect();
        let order = fastutil_set_order(&keys);
        let mut by_key: BTreeMap<i64, Rc<StructureStart>> = BTreeMap::new();
        for (k, st) in entries {
            by_key.insert(k, st);
        }
        for k in order {
            if let Some(st) = by_key.remove(&k) {
                refs.push(st);
            }
        }
    }
    refs
}

fn structure_references_in_cache(
    registry: &StructureRegistry,
    cache: &mut OverworldCache,
    seed: i64,
    cx: i32,
    cz: i32,
) -> Vec<Rc<StructureStart>> {
    if let Some(r) = cache.structure_references.get(&(cx, cz)) {
        return r.clone();
    }
    for sx in (cx - 8)..=(cx + 8) {
        for sz in (cz - 8)..=(cz + 8) {
            ensure_structure_starts_in_cache(registry, cache, seed, sx, sz);
        }
    }
    let refs = build_structure_references(&cache.structure_starts, cx, cz);
    cache.structure_references.insert((cx, cz), refs.clone());
    refs
}

fn find_biome_horizontal(
    world: &mut GeneratorStructureWorld,
    origin_x: i32,
    origin_y: i32,
    origin_z: i32,
    search_radius: i32,
    allowed: &[u16],
    random: &mut crate::math::LegacyRandom,
) -> Option<(i32, i32)> {
    let noise_center_x = origin_x >> 2;
    let noise_center_z = origin_z >> 2;
    let noise_radius = search_radius >> 2;
    let noise_y = origin_y >> 2;
    let mut result: Option<(i32, i32)> = None;
    let mut found = 0i32;
    // findClosest=false: only the full square at radius noiseRadius.
    let current_radius = noise_radius;
    for z in -current_radius..=current_radius {
        for x in -current_radius..=current_radius {
            let qx = noise_center_x + x;
            let qz = noise_center_z + z;
            let biome = world.noise_biome(qx, noise_y, qz);
            if allowed.contains(&biome) {
                if result.is_none() || random.next_int_bound(found + 1) == 0 {
                    result = Some(((qx * 4) >> 4, (qz * 4) >> 4));
                }
                found += 1;
            }
        }
    }
    result
}

fn compute_ring_positions(
    placement: &crate::structure::placement::ConcentricRingsPlacement,
    world: &mut GeneratorStructureWorld,
    seed: i64,
) -> Vec<(i32, i32)> {
    if placement.count == 0 {
        return Vec::new();
    }
    let distance = placement.distance;
    let count = placement.count;
    let mut out = Vec::with_capacity(count as usize);
    let mut random = crate::math::LegacyRandom::new(0);
    random.set_seed(seed);
    let mut angle = random.next_double() * core::f64::consts::PI * 2.0;
    let mut position_in_circle = 0;
    let mut circle = 0;
    let mut spread = placement.spread;
    for i in 0..count {
        let dist = (4 * distance + distance * circle * 6) as f64
            + (random.next_double() - 0.5) * (distance as f64 * 2.5);
        let initial_x = crate::math::floor_f64(libm::cos(angle) * dist + 0.5) as i64 as i32;
        let initial_z = crate::math::floor_f64(libm::sin(angle) * dist + 0.5) as i64 as i32;
        let mut biome_search_random = crate::math::LegacyRandom::new(random.next_long());
        let found = find_biome_horizontal(
            world,
            initial_x * 16 + 8,
            0,
            initial_z * 16 + 8,
            112,
            &placement.preferred_biomes,
            &mut biome_search_random,
        );
        out.push(found.unwrap_or((initial_x, initial_z)));
        angle += (core::f64::consts::PI * 2.0) / spread as f64;
        position_in_circle += 1;
        if position_in_circle == spread {
            circle += 1;
            position_in_circle = 0;
            spread += 2 * spread / (circle + 1);
            spread = spread.min(count - i);
            angle += random.next_double() * core::f64::consts::PI * 2.0;
        }
    }
    out
}

/// Vanilla 26.4.1 overworld noise-based generator.
pub struct OverworldGenerator {
    seed: i64,
    cache: OverworldCache,
    structures: Option<StructureRegistry>,
    structures_enabled: bool,
}

impl OverworldGenerator {
    pub fn new(seed: i64) -> Self {
        Self::new_with_structures(seed, true)
    }

    /// Creates a generator with structure generation optionally disabled
    /// (equivalent to vanilla `generate-structures=false`).
    pub fn new_with_structures(seed: i64, structures_enabled: bool) -> Self {
        let mut xr = XoroshiroRandom::new(seed);
        let main_random_factory = xr.fork_positional();
        let mut aquifer_base = main_random_factory.from_hash_of("minecraft:aquifer");
        let aquifer_random_factory = aquifer_base.fork_positional();
        let density = DensityWorld::new(&main_random_factory, seed);
        let biome_params = BiomeParameters::load();
        let biome_climate = BiomeClimateNoises::new();
        Self {
            seed,
            cache: OverworldCache {
                seed,
                density,
                biome_params,
                biome_climate,
                main_random_factory,
                aquifer_random_factory,
                noise_biomes: BTreeMap::new(),
                feature_registry: None,
                feature_terrain: BTreeMap::new(),
                terrain_marks: BTreeMap::new(),
                biome_resolvers: BTreeMap::new(),
                biome_palettes: BTreeMap::new(),
                base_columns: BTreeMap::new(),
                structure_starts: BTreeMap::new(),
                structure_references: BTreeMap::new(),
                stronghold_rings: None,
                possible_biomes: None,
            },
            structures: None,
            structures_enabled,
        }
    }

    pub fn set_structures_enabled(&mut self, enabled: bool) {
        self.structures_enabled = enabled;
    }

    pub fn seed(&self) -> i64 {
        self.seed
    }

    /// Ensures and returns the quart-resolution biome data for a chunk.
    pub fn noise_biome_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &NoiseBiomeChunk {
        let pos = ChunkPos::new(chunk_x, chunk_z);
        if !self.cache.noise_biomes.contains_key(&pos) {
            let chunk = crate::terrain::compute_noise_biome_chunk(
                &self.cache.density,
                &self.cache.biome_params,
                chunk_x,
                chunk_z,
            );
            self.cache.noise_biomes.insert(pos, chunk);
        }
        &self.cache.noise_biomes[&pos]
    }

    /// Resolves a quart-resolution noise biome through the cached neighbor chunks.
    pub fn noise_biome_at_quart(&mut self, quart_x: i32, quart_y: i32, quart_z: i32) -> u16 {
        resolve_noise_biome(
            &self.cache.density,
            &self.cache.biome_params,
            &mut self.cache.noise_biomes,
            quart_x,
            quart_y,
            quart_z,
        )
    }

    /// Biome at a block position after vanilla biome zooming (same result as
    /// `LevelChunk#getBiome` for overworld chunks).
    pub fn biome_at(&mut self, block_x: i32, block_y: i32, block_z: i32) -> u16 {
        let clamped_y = clamp_i32(
            block_y,
            OVERWORLD_MIN_Y,
            OVERWORLD_MIN_Y + OVERWORLD_HEIGHT - 1,
        );
        let zoom = BiomeZoom::new(block_x >> 4, block_z >> 4, self.seed);
        let (world, params, noise_biomes) = (
            &self.cache.density,
            &self.cache.biome_params,
            &mut self.cache.noise_biomes,
        );
        zoom.get_biome(block_x, clamped_y, block_z, |qx, qy, qz| {
            resolve_noise_biome(world, params, noise_biomes, qx, qy, qz)
        })
    }

    /// Biome at a quart coordinate as stored in a chunk's `NoiseBiomeChunk`
    /// (clamped to the overworld quart Y range [-16, 79]).
    pub fn biome_at_quart(&mut self, quart_x: i32, quart_y: i32, quart_z: i32) -> u16 {
        let chunk_x = quart_x >> 2;
        let chunk_z = quart_z >> 2;
        let pos = ChunkPos::new(chunk_x, chunk_z);
        if !self.cache.noise_biomes.contains_key(&pos) {
            let chunk = crate::terrain::compute_noise_biome_chunk(
                &self.cache.density,
                &self.cache.biome_params,
                chunk_x,
                chunk_z,
            );
            self.cache.noise_biomes.insert(pos, chunk);
        }
        self.cache.noise_biomes[&pos].get_noise_biome(quart_x, quart_y, quart_z)
    }

    fn ensure_feature_registry(&mut self) {
        if self.cache.feature_registry.is_none() {
            self.cache.feature_registry = Some(FeatureRegistry::load());
        }
    }

    fn ensure_structure_registry(&mut self) {
        if !self.structures_enabled {
            return;
        }
        if self.structures.is_none() {
            self.structures = Some(StructureRegistry::load());
        }
    }

    fn ensure_stronghold_rings(&mut self) {
        if !self.structures_enabled {
            return;
        }
        if self.cache.stronghold_rings.is_some() {
            return;
        }
        self.ensure_structure_registry();
        let placement = self.structures.as_ref().and_then(|r| {
            r.sets.iter().find_map(|set| match &set.placement {
                StructurePlacement::ConcentricRings(p) => Some(p.clone()),
                _ => None,
            })
        });
        let rings = if let Some(p) = placement {
            if self.cache.possible_biomes.is_none() {
                self.cache.possible_biomes = Some(self.cache.biome_params.possible_biomes());
            }
            let OverworldCache {
                density,
                biome_params,
                biome_climate,
                aquifer_random_factory,
                noise_biomes,
                base_columns,
                ..
            } = &mut self.cache;
            let mut world = GeneratorStructureWorld {
                density,
                biome_params,
                biome_climate,
                aquifer_random_factory: *aquifer_random_factory,
                noise_biomes,
                base_columns,
            };
            compute_ring_positions(&p, &mut world, self.seed)
        } else {
            Vec::new()
        };
        self.cache.stronghold_rings = Some(rings);
    }

    fn ensure_structure_starts(&mut self, cx: i32, cz: i32) {
        if !self.structures_enabled {
            return;
        }
        if self.cache.structure_starts.contains_key(&(cx, cz)) {
            return;
        }
        self.ensure_stronghold_rings();
        self.ensure_structure_registry();
        if let Some(registry) = self.structures.as_ref() {
            ensure_structure_starts_in_cache(registry, &mut self.cache, self.seed, cx, cz);
        }
    }

    fn structure_references_for(&mut self, cx: i32, cz: i32) -> Vec<Rc<StructureStart>> {
        if !self.structures_enabled {
            return Vec::new();
        }
        self.ensure_stronghold_rings();
        self.ensure_structure_registry();
        if let Some(registry) = self.structures.as_ref() {
            structure_references_in_cache(registry, &mut self.cache, self.seed, cx, cz)
        } else {
            Vec::new()
        }
    }

    fn terrain_entry(&mut self, cx: i32, cz: i32) -> TerrainEntry {
        let pos = ChunkPos::new(cx, cz);
        if let Some(entry) = self.cache.feature_terrain.get(&pos) {
            return TerrainEntry {
                chunk: entry.chunk.clone(),
                marks: entry.marks.clone(),
            };
        }
        let mut chunk = Chunk::with_min_y(OVERWORLD_MIN_Y);
        let mut marks = PostProcessMarks::new();
        let refs = if self.structures_enabled {
            self.structure_references_for(cx, cz)
        } else {
            Vec::new()
        };
        let beard = if self.structures_enabled {
            Some(Rc::new(Beardifier::for_structures_in_chunk(&refs, cx, cz)))
        } else {
            None
        };
        self.cache.density.set_beardifier(beard);
        {
            let cache = &mut self.cache;
            let OverworldCache {
                density,
                biome_params,
                biome_climate,
                main_random_factory,
                aquifer_random_factory,
                noise_biomes,
                ..
            } = cache;
            build_overworld_terrain(
                density,
                biome_params,
                biome_climate,
                *main_random_factory,
                *aquifer_random_factory,
                self.seed,
                cx,
                cz,
                &mut chunk,
                noise_biomes,
                &mut marks,
            );
        }
        self.cache.density.set_beardifier(None);
        let entry = TerrainEntry {
            chunk: chunk.clone(),
            marks,
        };
        self.cache.feature_terrain.insert(
            pos,
            TerrainEntry {
                chunk,
                marks: entry.marks.clone(),
            },
        );
        entry
    }

    fn ensure_biome_resolver(&mut self, cx: i32, cz: i32) {
        let pos = ChunkPos::new(cx, cz);
        if self.cache.biome_resolvers.contains_key(&pos) {
            return;
        }
        for dx in -1..=1 {
            for dz in -1..=1 {
                self.noise_biome_chunk(cx + dx, cz + dz);
            }
        }
        let resolver = {
            let cache = &self.cache;
            BiomeResolverChunk::new(cx, cz, self.seed, |qx, qy, qz| {
                let ncx = qx >> 2;
                let ncz = qz >> 2;
                cache
                    .noise_biomes
                    .get(&ChunkPos::new(ncx, ncz))
                    .map(|c| c.get_noise_biome(qx, qy, qz))
                    .unwrap_or(0)
            })
        };
        self.cache.biome_resolvers.insert(pos, resolver);
    }

    fn biome_palette(&mut self, cx: i32, cz: i32) -> alloc::vec::Vec<u16> {
        let pos = ChunkPos::new(cx, cz);
        if let Some(p) = self.cache.biome_palettes.get(&pos) {
            return p.clone();
        }
        self.ensure_biome_resolver(cx, cz);
        let palette = self.cache.biome_resolvers[&pos].collect_palette();
        self.cache.biome_palettes.insert(pos, palette.clone());
        palette
    }

    fn build_feature_region(
        &mut self,
        cx: i32,
        cz: i32,
        center_chunk: &Chunk<OVERWORLD_SECTIONS>,
    ) -> FeatureRegion<OVERWORLD_SECTIONS> {
        for dx in -3..=3 {
            for dz in -3..=3 {
                self.noise_biome_chunk(cx + dx, cz + dz);
            }
        }
        for dx in -2..=2 {
            for dz in -2..=2 {
                self.ensure_biome_resolver(cx + dx, cz + dz);
            }
        }
        for dx in -2..=2 {
            for dz in -2..=2 {
                let _ = self.biome_palette(cx + dx, cz + dz);
            }
        }
        let mut region = FeatureRegion::new(cx, cz, OVERWORLD_MIN_Y, OVERWORLD_HEIGHT);
        region.seed = self.seed;
        region.main_random_factory = self.cache.main_random_factory;
        for dx in -2..=2 {
            for dz in -2..=2 {
                let ccx = cx + dx;
                let ccz = cz + dz;
                if dx == 0 && dz == 0 {
                    let marks = match self.cache.terrain_marks.get(&ChunkPos::new(ccx, ccz)) {
                        Some(m) => m.clone(),
                        None => {
                            let entry = self.terrain_entry(ccx, ccz);
                            self.cache
                                .terrain_marks
                                .insert(ChunkPos::new(ccx, ccz), entry.marks.clone());
                            entry.marks
                        }
                    };
                    region.insert_chunk_with_marks(ccx, ccz, center_chunk.clone(), marks);
                } else {
                    let entry = self.terrain_entry(ccx, ccz);
                    region.insert_chunk_with_marks(ccx, ccz, entry.chunk, entry.marks);
                }
            }
        }
        for dx in -2..=2 {
            for dz in -2..=2 {
                let pos = ChunkPos::new(cx + dx, cz + dz);
                region
                    .biomes
                    .insert((cx + dx, cz + dz), self.cache.biome_resolvers[&pos].clone());
            }
        }
        region
    }

    fn possible_biomes_for(&self, cx: i32, cz: i32) -> alloc::vec::Vec<u16> {
        let mut set = BTreeSet::new();
        for dx in -1..=1 {
            for dz in -1..=1 {
                if let Some(pal) = self
                    .cache
                    .biome_palettes
                    .get(&ChunkPos::new(cx + dx, cz + dz))
                {
                    for &b in pal {
                        set.insert(b);
                    }
                }
            }
        }
        set.into_iter().collect()
    }

    fn apply_biome_decoration(
        &self,
        region: &mut FeatureRegion<OVERWORLD_SECTIONS>,
        cx: i32,
        cz: i32,
        possible_biomes: &[u16],
        structure_refs: Option<&[Rc<StructureStart>]>,
        structure_registry: Option<&StructureRegistry>,
    ) {
        use crate::generated::feature_data::{BIOME_FEATURE_STEPS, FEATURE_STEPS};
        let (mut random, decoration_seed) = decoration_random(self.seed, cx, cz);
        let registry = self
            .cache
            .feature_registry
            .as_ref()
            .expect("feature registry");
        let origin = Pos::new(cx * 16, OVERWORLD_MIN_Y, cz * 16);
        let generation_steps = FEATURE_STEPS.len().max(11);
        for step in 0..generation_steps {
            if let Some(sreg) = structure_registry {
                let mut structure_index = 0i32;
                for structure in sreg.structures.iter() {
                    if structure.step as usize != step {
                        continue;
                    }
                    random.set_feature_seed(decoration_seed, structure_index, step as i32);
                    if let Some(refs) = structure_refs {
                        let ctx = PostProcessContext {
                            registry: sreg,
                            feature_registry: registry,
                            world_seed: self.seed,
                        };
                        let chunk_bb = BBox::new(
                            cx * 16,
                            OVERWORLD_MIN_Y + 1,
                            cz * 16,
                            cx * 16 + 15,
                            OVERWORLD_MIN_Y + OVERWORLD_HEIGHT - 1,
                            cz * 16 + 15,
                        );
                        for start in refs {
                            if start.structure.name == structure.name {
                                start.place_in_chunk(region, &ctx, &mut random, &chunk_bb, cx, cz);
                            }
                        }
                    }
                    structure_index += 1;
                }
            }
            let Some(&step_features) = FEATURE_STEPS.get(step) else {
                continue;
            };
            let mut possible = BTreeSet::new();
            for &biome in possible_biomes {
                if let Some(biome_steps) = BIOME_FEATURE_STEPS.get(biome as usize) {
                    if let Some(list) = biome_steps.get(step) {
                        for &pos in list.iter() {
                            if (pos as usize) < step_features.len() {
                                possible.insert(pos);
                            }
                        }
                    }
                }
            }
            for local_idx in possible {
                let global_idx = step_features[local_idx as usize] as usize;
                random.set_feature_seed(decoration_seed, local_idx as i32, step as i32);
                let placed = &registry.placed[global_idx];
                let _ = place_placed_feature(
                    placed,
                    registry,
                    region,
                    &mut random,
                    origin,
                    Some(global_idx),
                    &registry.info_noise,
                );
            }
        }
    }

    fn decorate_features_region(
        &mut self,
        cx: i32,
        cz: i32,
        chunk: &mut Chunk<OVERWORLD_SECTIONS>,
        order: &[(i32, i32)],
    ) {
        self.ensure_feature_registry();
        let mut region = self.build_feature_region(cx, cz, chunk);
        let mut refs_by_center: BTreeMap<(i32, i32), Vec<Rc<StructureStart>>> = BTreeMap::new();
        if self.structures_enabled {
            for &(dx, dz) in order {
                let center_cx = cx + dx;
                let center_cz = cz + dz;
                refs_by_center.insert(
                    (center_cx, center_cz),
                    self.structure_references_for(center_cx, center_cz),
                );
            }
        }
        let structure_registry = if self.structures_enabled {
            self.structures.as_ref()
        } else {
            None
        };
        for &(dx, dz) in order {
            let center_cx = cx + dx;
            let center_cz = cz + dz;
            region.center_cx = center_cx;
            region.center_cz = center_cz;
            let region_factory = region
                .main_random_factory
                .from_hash_of("minecraft:worldgen_region_random")
                .fork_positional();
            region.level_random = region_factory.at(center_cx * 16, 0, center_cz * 16);
            let possible = self.possible_biomes_for(center_cx, center_cz);
            let refs = refs_by_center
                .get(&(center_cx, center_cz))
                .map(|v| v.as_slice());
            self.apply_biome_decoration(
                &mut region,
                center_cx,
                center_cz,
                &possible,
                refs,
                structure_registry,
            );
        }
        // Vanilla promotes the generated chunks around the target through
        // `LevelChunk.postProcessGeneration` in chunk raster order.
        for dx in -1..=1 {
            for dz in -1..=1 {
                run_post_processing(&mut region, cx + dx, cz + dz);
            }
        }
        if let Some(rc) = region.chunks.remove(&(cx, cz)) {
            *chunk = rc.chunk;
        }
    }

    fn decorate_features_center(
        &mut self,
        cx: i32,
        cz: i32,
        chunk: &mut Chunk<OVERWORLD_SECTIONS>,
    ) {
        // Vanilla `ChunkGenerationTask` schedules each ChunkStatus layer in
        // ascending X then ascending Z order. Restricting that global raster
        // order to the 3x3 centers whose write radius reaches this chunk gives
        // dx ascending (outer), dz ascending (inner).
        let order = [
            (-1, -1),
            (-1, 0),
            (-1, 1),
            (0, -1),
            (0, 0),
            (0, 1),
            (1, -1),
            (1, 0),
            (1, 1),
        ];
        self.decorate_features_region(cx, cz, chunk, &order);
    }

    // Inherent convenience methods (also available through WorldGenerator).
    fn gen(&mut self, chunk_x: i32, chunk_z: i32) -> Chunk<OVERWORLD_SECTIONS> {
        self.gen_until(chunk_x, chunk_z, GenerationPhase::Full)
    }

    /// Generates a full chunk (`ChunkStatus.FULL` equivalent for terrain).
    pub fn generate(&mut self, chunk_x: i32, chunk_z: i32) -> Chunk<OVERWORLD_SECTIONS> {
        self.gen(chunk_x, chunk_z)
    }

    pub fn gen_until(
        &mut self,
        chunk_x: i32,
        chunk_z: i32,
        phase: GenerationPhase,
    ) -> Chunk<OVERWORLD_SECTIONS> {
        let mut chunk = Chunk::with_min_y(OVERWORLD_MIN_Y);
        let pos = ChunkPos::new(chunk_x, chunk_z);
        for p in GenerationPhase::ALL {
            if p > phase {
                break;
            }
            self.generate_phase(pos, p, &mut chunk);
        }
        chunk
    }

    pub fn gen_noise_biomes(&mut self, chunk_x: i32, chunk_z: i32) -> Chunk<OVERWORLD_SECTIONS> {
        self.noise_biome_chunk(chunk_x, chunk_z);
        Chunk::with_min_y(OVERWORLD_MIN_Y)
    }

    pub fn gen_biomes(
        &mut self,
        chunk_x: i32,
        chunk_z: i32,
        chunk: Chunk<OVERWORLD_SECTIONS>,
    ) -> Chunk<OVERWORLD_SECTIONS> {
        let pos = ChunkPos::new(chunk_x, chunk_z);
        for dx in -1..=1 {
            for dz in -1..=1 {
                self.noise_biome_chunk(chunk_x + dx, chunk_z + dz);
            }
        }
        let _ = pos;
        chunk
    }

    pub fn gen_terrain(
        &mut self,
        chunk_x: i32,
        chunk_z: i32,
        mut chunk: Chunk<OVERWORLD_SECTIONS>,
    ) -> Chunk<OVERWORLD_SECTIONS> {
        self.generate_phase(
            ChunkPos::new(chunk_x, chunk_z),
            GenerationPhase::Terrain,
            &mut chunk,
        );
        chunk
    }

    pub fn gen_features(
        &mut self,
        chunk_x: i32,
        chunk_z: i32,
        mut chunk: Chunk<OVERWORLD_SECTIONS>,
    ) -> Chunk<OVERWORLD_SECTIONS> {
        self.decorate_features_center(chunk_x, chunk_z, &mut chunk);
        chunk
    }
}

impl WorldGenerator<OVERWORLD_SECTIONS> for OverworldGenerator {
    type Cache = OverworldCache;

    fn cache(&self) -> &Self::Cache {
        &self.cache
    }

    fn cache_mut(&mut self) -> &mut Self::Cache {
        &mut self.cache
    }

    fn min_y(&self) -> i32 {
        OVERWORLD_MIN_Y
    }

    fn generate_phase(
        &mut self,
        pos: ChunkPos,
        phase: GenerationPhase,
        chunk: &mut Chunk<OVERWORLD_SECTIONS>,
    ) {
        match phase {
            GenerationPhase::StructureStarts => {
                self.ensure_structure_starts(pos.x, pos.z);
            }
            GenerationPhase::StructureReferences => {
                let _ = self.structure_references_for(pos.x, pos.z);
            }
            GenerationPhase::NoiseBiomes => {
                self.noise_biome_chunk(pos.x, pos.z);
            }
            GenerationPhase::Biomes => {
                for dx in -1..=1 {
                    for dz in -1..=1 {
                        self.noise_biome_chunk(pos.x + dx, pos.z + dz);
                    }
                }
            }
            GenerationPhase::Terrain => {
                let mut marks = PostProcessMarks::new();
                let refs = if self.structures_enabled {
                    self.structure_references_for(pos.x, pos.z)
                } else {
                    Vec::new()
                };
                let beard = if self.structures_enabled {
                    Some(Rc::new(Beardifier::for_structures_in_chunk(
                        &refs, pos.x, pos.z,
                    )))
                } else {
                    None
                };
                self.cache.density.set_beardifier(beard);
                {
                    let cache = &mut self.cache;
                    let world = &cache.density;
                    let params = &cache.biome_params;
                    let climate = &cache.biome_climate;
                    let main_factory = cache.main_random_factory;
                    let aquifer_factory = cache.aquifer_random_factory;
                    let noise_biomes = &mut cache.noise_biomes;
                    build_overworld_terrain(
                        world,
                        params,
                        climate,
                        main_factory,
                        aquifer_factory,
                        self.seed,
                        pos.x,
                        pos.z,
                        chunk,
                        noise_biomes,
                        &mut marks,
                    );
                }
                self.cache.density.set_beardifier(None);
                self.cache.terrain_marks.insert(pos, marks);
            }
            GenerationPhase::Features => {
                self.decorate_features_center(pos.x, pos.z, chunk);
            }
            GenerationPhase::Full => {}
        }
    }
}

// ---------------------------------------------------------------------------
// Nether / End noise generators
// ---------------------------------------------------------------------------

const NETHER_SECTIONS: usize = 16;
const NETHER_MIN_Y: i32 = 0;
const NETHER_HEIGHT: i32 = 256;
const NETHER_NOISE_HEIGHT: i32 = 128;
const NETHER_SEA_LEVEL: i32 = 32;

#[allow(dead_code)]
pub(crate) const END_SECTIONS: usize = 16;
const END_MIN_Y: i32 = 0;
const END_HEIGHT: i32 = 256;
const END_NOISE_HEIGHT: i32 = 128;
const END_SEA_LEVEL: i32 = 0;

pub struct DimensionTerrainEntry {
    chunk: Chunk<NETHER_SECTIONS>,
    marks: PostProcessMarks<NETHER_SECTIONS>,
}

#[allow(dead_code)]
pub struct NoiseDimensionCache {
    dimension: crate::feature::region::DimensionKind,
    seed: i64,
    density: DensityWorld,
    biome_params: BiomeParameters,
    biome_climate: BiomeClimateNoises,
    main_random_factory: PositionalRandomFactory,
    aquifer_random_factory: PositionalRandomFactory,
    noise_biomes: BTreeMap<ChunkPos, NoiseBiomeChunk>,
    biome_resolvers: BTreeMap<ChunkPos, BiomeResolverChunk>,
    biome_palettes: BTreeMap<ChunkPos, alloc::vec::Vec<u16>>,
    terrain_marks: BTreeMap<ChunkPos, PostProcessMarks<NETHER_SECTIONS>>,
    feature_terrain: BTreeMap<ChunkPos, DimensionTerrainEntry>,
    feature_registry: Option<FeatureRegistry>,
    base_columns: BTreeMap<(i32, i32), (i32, i32)>,
    structure_starts: BTreeMap<(i32, i32), Vec<Rc<StructureStart>>>,
    structure_references: BTreeMap<(i32, i32), Vec<Rc<StructureStart>>>,
}

struct NoiseDimensionStructureWorld<'a> {
    source: crate::terrain::DimensionBiomeSource,
    settings: crate::terrain::TerrainSettings,
    density: &'a DensityWorld,
    biome_params: &'a BiomeParameters,
    biome_climate: &'a BiomeClimateNoises,
    aquifer_random_factory: PositionalRandomFactory,
    base_columns: &'a mut BTreeMap<(i32, i32), (i32, i32)>,
    gen_depth: i32,
}

impl<'a> StructureWorld for NoiseDimensionStructureWorld<'a> {
    fn min_y(&self) -> i32 {
        self.settings.chunk_min_y
    }
    fn height(&self) -> i32 {
        self.settings.chunk_height
    }
    fn sea_level(&self) -> i32 {
        self.density.sea_level
    }
    fn gen_depth(&self) -> i32 {
        self.gen_depth
    }
    fn first_free_height(
        &mut self,
        x: i32,
        z: i32,
        heightmap: crate::feature::region::HeightmapType,
    ) -> i32 {
        let (top, solid) = self.base_column_heights(x, z);
        match heightmap {
            crate::feature::region::HeightmapType::WorldSurfaceWg
            | crate::feature::region::HeightmapType::WorldSurface => top + 1,
            _ => solid + 1,
        }
    }
    fn base_column_heights(&mut self, x: i32, z: i32) -> (i32, i32) {
        if let Some(v) = self.base_columns.get(&(x, z)) {
            return *v;
        }
        let v = crate::terrain::base_column_heights_for(
            self.density,
            self.aquifer_random_factory,
            &self.settings,
            x,
            z,
        );
        self.base_columns.insert((x, z), v);
        v
    }
    fn noise_biome(&mut self, quart_x: i32, quart_y: i32, quart_z: i32) -> u16 {
        crate::terrain::compute_biome_get_for(
            self.source,
            self.density,
            self.biome_params,
            quart_x,
            quart_y,
            quart_z,
        )
    }
    fn biomes_within(&mut self, x: i32, y: i32, z: i32, radius: i32) -> Vec<u16> {
        let x0 = (x - radius) >> 2;
        let y0 = (y - radius) >> 2;
        let z0 = (z - radius) >> 2;
        let x1 = (x + radius) >> 2;
        let y1 = (y + radius) >> 2;
        let z1 = (z + radius) >> 2;
        let mut set = BTreeSet::new();
        for qz in z0..=z1 {
            for qx in x0..=x1 {
                for qy in y0..=y1 {
                    set.insert(self.noise_biome(qx, qy, qz));
                }
            }
        }
        set.into_iter().collect()
    }
    fn base_column_flags(&mut self, x: i32, z: i32) -> Vec<u8> {
        crate::terrain::base_column_flags_for(
            self.density,
            self.aquifer_random_factory,
            &self.settings,
            x,
            z,
        )
    }
    fn cold_enough_to_snow(&mut self, biome: u16, x: i32, y: i32, z: i32, sea_level: i32) -> bool {
        self.biome_climate
            .cold_enough_to_snow(biome, x, y, z, sea_level)
    }
}

pub(crate) struct NoiseDimensionGenerator {
    dimension: crate::feature::region::DimensionKind,
    seed: i64,
    cache: NoiseDimensionCache,
    structures: Option<StructureRegistry>,
    structures_enabled: bool,
    terrain_settings: crate::terrain::TerrainSettings,
    chunk_min_y: i32,
    chunk_height: i32,
    noise_height: i32,
    sea_level: i32,
}

#[allow(dead_code)]
impl NoiseDimensionGenerator {
    fn new(
        dimension: crate::feature::region::DimensionKind,
        seed: i64,
        structures_enabled: bool,
    ) -> Self {
        let (chunk_min_y, chunk_height, noise_height, sea_level, terrain_settings) = match dimension
        {
            crate::feature::region::DimensionKind::Nether => (
                NETHER_MIN_Y,
                NETHER_HEIGHT,
                NETHER_NOISE_HEIGHT,
                NETHER_SEA_LEVEL,
                crate::terrain::TerrainSettings::nether(),
            ),
            crate::feature::region::DimensionKind::End => (
                END_MIN_Y,
                END_HEIGHT,
                END_NOISE_HEIGHT,
                END_SEA_LEVEL,
                crate::terrain::TerrainSettings::end(),
            ),
            crate::feature::region::DimensionKind::Overworld => unreachable!(),
        };
        let mut legacy = crate::math::LegacyRandom::new(seed);
        let main_random_factory = legacy.fork_positional();
        let density = DensityWorld::new_with_settings(
            &main_random_factory,
            seed,
            true,
            chunk_min_y,
            noise_height,
            sea_level,
        );
        let biome_params = match dimension {
            crate::feature::region::DimensionKind::Nether => BiomeParameters::load_nether(),
            _ => BiomeParameters::empty(),
        };
        let biome_climate = BiomeClimateNoises::new();
        let mut aquifer_base = main_random_factory.from_hash_of("minecraft:aquifer");
        let aquifer_random_factory = aquifer_base.fork_positional();
        Self {
            dimension,
            seed,
            cache: NoiseDimensionCache {
                dimension,
                seed,
                density,
                biome_params,
                biome_climate,
                main_random_factory,
                aquifer_random_factory,
                noise_biomes: BTreeMap::new(),
                biome_resolvers: BTreeMap::new(),
                biome_palettes: BTreeMap::new(),
                terrain_marks: BTreeMap::new(),
                feature_terrain: BTreeMap::new(),
                feature_registry: None,
                base_columns: BTreeMap::new(),
                structure_starts: BTreeMap::new(),
                structure_references: BTreeMap::new(),
            },
            structures: None,
            structures_enabled,
            terrain_settings,
            chunk_min_y,
            chunk_height,
            noise_height,
            sea_level,
        }
    }

    pub(crate) fn set_structures_enabled(&mut self, enabled: bool) {
        self.structures_enabled = enabled;
    }

    pub(crate) fn seed(&self) -> i64 {
        self.seed
    }

    fn biome_source(&self) -> crate::terrain::DimensionBiomeSource {
        match self.dimension {
            crate::feature::region::DimensionKind::Nether => {
                crate::terrain::DimensionBiomeSource::Nether
            }
            crate::feature::region::DimensionKind::End => crate::terrain::DimensionBiomeSource::End,
            crate::feature::region::DimensionKind::Overworld => {
                crate::terrain::DimensionBiomeSource::Overworld
            }
        }
    }

    fn possible_biome_list(&self) -> Vec<u16> {
        match self.dimension {
            crate::feature::region::DimensionKind::Nether => {
                self.cache.biome_params.possible_biomes()
            }
            crate::feature::region::DimensionKind::End => {
                let mut out = Vec::new();
                for name in [
                    "the_end",
                    "end_highlands",
                    "end_midlands",
                    "small_end_islands",
                    "end_barrens",
                ] {
                    if let Some(id) = crate::biome::biome_id_by_name(name) {
                        out.push(id);
                    }
                }
                out
            }
            crate::feature::region::DimensionKind::Overworld => {
                self.cache.biome_params.possible_biomes()
            }
        }
    }

    fn ensure_structure_registry(&mut self) {
        if !self.structures_enabled {
            return;
        }
        if self.structures.is_none() {
            self.structures = Some(StructureRegistry::load());
        }
    }

    fn ensure_structure_starts(&mut self, cx: i32, cz: i32) {
        if !self.structures_enabled {
            return;
        }
        if self.cache.structure_starts.contains_key(&(cx, cz)) {
            return;
        }
        self.ensure_structure_registry();
        let possible = self.possible_biome_list();
        let settings = self.terrain_settings;
        let source = self.biome_source();
        let seed = self.seed;
        let mut starts = Vec::new();
        if let Some(registry) = self.structures.as_ref() {
            {
                let NoiseDimensionCache {
                    density,
                    biome_params,
                    biome_climate,
                    aquifer_random_factory,
                    base_columns,
                    ..
                } = &mut self.cache;
                let mut world = NoiseDimensionStructureWorld {
                    source,
                    settings,
                    density,
                    biome_params,
                    biome_climate,
                    aquifer_random_factory: *aquifer_random_factory,
                    base_columns,
                    gen_depth: self.noise_height,
                };
                for set in &registry.sets {
                    if !possible_set(set, registry, &possible) {
                        continue;
                    }
                    if !set
                        .placement
                        .is_structure_chunk(registry, seed, cx, cz, None)
                    {
                        continue;
                    }
                    if let Some(start) =
                        try_generate_set_start(registry, set, &mut world, seed, cx, cz)
                    {
                        starts.push(Rc::new(start));
                    }
                }
            }
        }
        self.cache.structure_starts.insert((cx, cz), starts);
    }

    fn structure_references_for(&mut self, cx: i32, cz: i32) -> Vec<Rc<StructureStart>> {
        if !self.structures_enabled {
            return Vec::new();
        }
        if let Some(r) = self.cache.structure_references.get(&(cx, cz)) {
            return r.clone();
        }
        for sx in (cx - 8)..=(cx + 8) {
            for sz in (cz - 8)..=(cz + 8) {
                self.ensure_structure_starts(sx, sz);
            }
        }
        let refs = build_structure_references(&self.cache.structure_starts, cx, cz);
        self.cache
            .structure_references
            .insert((cx, cz), refs.clone());
        refs
    }

    fn noise_biome_chunk(&mut self, chunk_x: i32, chunk_z: i32) -> &NoiseBiomeChunk {
        let pos = ChunkPos::new(chunk_x, chunk_z);
        let dimension = self.dimension;
        let chunk_min_y = self.chunk_min_y;
        let chunk_height = self.chunk_height;
        if !self.cache.noise_biomes.contains_key(&pos) {
            let chunk = crate::terrain::compute_noise_biome_chunk_for(
                match dimension {
                    crate::feature::region::DimensionKind::Nether => {
                        crate::terrain::DimensionBiomeSource::Nether
                    }
                    crate::feature::region::DimensionKind::End => {
                        crate::terrain::DimensionBiomeSource::End
                    }
                    crate::feature::region::DimensionKind::Overworld => {
                        crate::terrain::DimensionBiomeSource::Overworld
                    }
                },
                &self.cache.density,
                &self.cache.biome_params,
                chunk_x,
                chunk_z,
                chunk_min_y,
                chunk_height,
            );
            self.cache.noise_biomes.insert(pos, chunk);
        }
        &self.cache.noise_biomes[&pos]
    }

    pub(crate) fn noise_biome_at_quart(&mut self, quart_x: i32, quart_y: i32, quart_z: i32) -> u16 {
        let dimension = self.dimension;
        let chunk_min_y = self.chunk_min_y;
        let chunk_height = self.chunk_height;
        let source = match dimension {
            crate::feature::region::DimensionKind::Nether => {
                crate::terrain::DimensionBiomeSource::Nether
            }
            crate::feature::region::DimensionKind::End => crate::terrain::DimensionBiomeSource::End,
            crate::feature::region::DimensionKind::Overworld => {
                crate::terrain::DimensionBiomeSource::Overworld
            }
        };
        crate::terrain::resolve_noise_biome_for(
            source,
            &self.cache.density,
            &self.cache.biome_params,
            &mut self.cache.noise_biomes,
            quart_x,
            quart_y,
            quart_z,
            chunk_min_y,
            chunk_height,
        )
    }

    fn terrain_entry(&mut self, cx: i32, cz: i32) -> DimensionTerrainEntry {
        let pos = ChunkPos::new(cx, cz);
        if let Some(entry) = self.cache.feature_terrain.get(&pos) {
            return DimensionTerrainEntry {
                chunk: entry.chunk.clone(),
                marks: entry.marks.clone(),
            };
        }
        let mut chunk = Chunk::with_min_y(self.chunk_min_y);
        let mut marks = PostProcessMarks::new();
        let settings = self.terrain_settings;
        let refs = if self.structures_enabled {
            self.structure_references_for(cx, cz)
        } else {
            Vec::new()
        };
        let beard = if self.structures_enabled {
            Some(Rc::new(Beardifier::for_structures_in_chunk(&refs, cx, cz)))
        } else {
            None
        };
        self.cache.density.set_beardifier(beard);
        {
            let cache = &mut self.cache;
            crate::terrain::build_noise_terrain(
                &cache.density,
                &cache.biome_params,
                &cache.biome_climate,
                cache.main_random_factory,
                cache.aquifer_random_factory,
                self.seed,
                cx,
                cz,
                &mut chunk,
                &mut cache.noise_biomes,
                &mut marks,
                &settings,
            );
        }
        self.cache.density.set_beardifier(None);
        let entry = DimensionTerrainEntry {
            chunk: chunk.clone(),
            marks,
        };
        self.cache.feature_terrain.insert(
            pos,
            DimensionTerrainEntry {
                chunk,
                marks: entry.marks.clone(),
            },
        );
        entry
    }

    fn ensure_biome_resolver(&mut self, cx: i32, cz: i32) {
        let pos = ChunkPos::new(cx, cz);
        if self.cache.biome_resolvers.contains_key(&pos) {
            return;
        }
        for dx in -1..=1 {
            for dz in -1..=1 {
                self.noise_biome_chunk(cx + dx, cz + dz);
            }
        }
        let dimension = self.dimension;
        let source = match dimension {
            crate::feature::region::DimensionKind::Nether => {
                crate::terrain::DimensionBiomeSource::Nether
            }
            crate::feature::region::DimensionKind::End => crate::terrain::DimensionBiomeSource::End,
            crate::feature::region::DimensionKind::Overworld => {
                crate::terrain::DimensionBiomeSource::Overworld
            }
        };
        let chunk_min_y = self.chunk_min_y;
        let chunk_height = self.chunk_height;
        let resolver = {
            let cache = &self.cache;
            BiomeResolverChunk::new_with_bounds(
                cx,
                cz,
                self.seed,
                chunk_min_y,
                chunk_height,
                |qx, qy, qz| {
                    let ncx = qx >> 2;
                    let ncz = qz >> 2;
                    match cache.noise_biomes.get(&ChunkPos::new(ncx, ncz)) {
                        Some(c) => {
                            let min_y = c.min_quart_y;
                            let max_y = c.min_quart_y + c.quart_height - 1;
                            c.get_noise_biome(qx, clamp_i32(qy, min_y, max_y), qz)
                        }
                        None => crate::terrain::compute_biome_get_for(
                            source,
                            &cache.density,
                            &cache.biome_params,
                            qx,
                            qy,
                            qz,
                        ),
                    }
                },
            )
        };
        self.cache.biome_resolvers.insert(pos, resolver);
    }

    fn biome_palette(&mut self, cx: i32, cz: i32) -> alloc::vec::Vec<u16> {
        let pos = ChunkPos::new(cx, cz);
        if let Some(p) = self.cache.biome_palettes.get(&pos) {
            return p.clone();
        }
        self.ensure_biome_resolver(cx, cz);
        let palette = self.cache.biome_resolvers[&pos].collect_palette();
        self.cache.biome_palettes.insert(pos, palette.clone());
        palette
    }

    fn build_feature_region(
        &mut self,
        cx: i32,
        cz: i32,
        center_chunk: &Chunk<NETHER_SECTIONS>,
    ) -> crate::feature::region::FeatureRegion<NETHER_SECTIONS> {
        for dx in -3..=3 {
            for dz in -3..=3 {
                self.noise_biome_chunk(cx + dx, cz + dz);
            }
        }
        for dx in -2..=2 {
            for dz in -2..=2 {
                self.ensure_biome_resolver(cx + dx, cz + dz);
            }
        }
        for dx in -2..=2 {
            for dz in -2..=2 {
                let _ = self.biome_palette(cx + dx, cz + dz);
            }
        }
        let mut region =
            crate::feature::region::FeatureRegion::new(cx, cz, self.chunk_min_y, self.chunk_height);
        region.seed = self.seed;
        region.main_random_factory = self.cache.main_random_factory;
        region.configure_dimension(
            self.dimension,
            self.chunk_min_y,
            self.noise_height.min(self.chunk_height),
            self.sea_level,
        );
        for dx in -2..=2 {
            for dz in -2..=2 {
                let ccx = cx + dx;
                let ccz = cz + dz;
                if dx == 0 && dz == 0 {
                    let marks = match self.cache.terrain_marks.get(&ChunkPos::new(ccx, ccz)) {
                        Some(m) => m.clone(),
                        None => {
                            let entry = self.terrain_entry(ccx, ccz);
                            self.cache
                                .terrain_marks
                                .insert(ChunkPos::new(ccx, ccz), entry.marks.clone());
                            entry.marks
                        }
                    };
                    region.insert_chunk_with_marks(ccx, ccz, center_chunk.clone(), marks);
                } else {
                    let entry = self.terrain_entry(ccx, ccz);
                    region.insert_chunk_with_marks(ccx, ccz, entry.chunk, entry.marks);
                }
            }
        }
        for dx in -2..=2 {
            for dz in -2..=2 {
                let pos = ChunkPos::new(cx + dx, cz + dz);
                region
                    .biomes
                    .insert((cx + dx, cz + dz), self.cache.biome_resolvers[&pos].clone());
            }
        }
        region
    }

    fn possible_biomes_for(&self, cx: i32, cz: i32) -> alloc::vec::Vec<u16> {
        let mut set = BTreeSet::new();
        for dx in -1..=1 {
            for dz in -1..=1 {
                if let Some(pal) = self
                    .cache
                    .biome_palettes
                    .get(&ChunkPos::new(cx + dx, cz + dz))
                {
                    for &b in pal {
                        set.insert(b);
                    }
                }
            }
        }
        set.into_iter().collect()
    }

    fn apply_biome_decoration(
        &self,
        region: &mut crate::feature::region::FeatureRegion<NETHER_SECTIONS>,
        cx: i32,
        cz: i32,
        possible_biomes: &[u16],
        structure_refs: Option<&[Rc<StructureStart>]>,
        structure_registry: Option<&StructureRegistry>,
    ) {
        use crate::feature::region::DimensionKind;
        use crate::generated::feature_data::{
            BIOME_FEATURE_STEPS, END_BIOME_FEATURE_STEPS, END_FEATURE_STEPS, FEATURE_STEPS,
            NETHER_BIOME_FEATURE_STEPS, NETHER_FEATURE_STEPS,
        };
        let (feature_steps, biome_steps) = match self.dimension {
            DimensionKind::Overworld => (FEATURE_STEPS, BIOME_FEATURE_STEPS),
            DimensionKind::Nether => (NETHER_FEATURE_STEPS, NETHER_BIOME_FEATURE_STEPS),
            DimensionKind::End => (END_FEATURE_STEPS, END_BIOME_FEATURE_STEPS),
        };
        let (mut random, decoration_seed) = decoration_random(self.seed, cx, cz);
        let registry = self
            .cache
            .feature_registry
            .as_ref()
            .expect("feature registry");
        let origin = Pos::new(cx * 16, self.chunk_min_y, cz * 16);
        let generation_steps = feature_steps.len().max(11);
        for step in 0..generation_steps {
            if let Some(sreg) = structure_registry {
                let mut structure_index = 0i32;
                for structure in sreg.structures.iter() {
                    if structure.step as usize != step {
                        continue;
                    }
                    random.set_feature_seed(decoration_seed, structure_index, step as i32);
                    if let Some(refs) = structure_refs {
                        let ctx = PostProcessContext {
                            registry: sreg,
                            feature_registry: registry,
                            world_seed: self.seed,
                        };
                        let chunk_bb = BBox::new(
                            cx * 16,
                            self.chunk_min_y + 1,
                            cz * 16,
                            cx * 16 + 15,
                            self.chunk_min_y + self.chunk_height - 1,
                            cz * 16 + 15,
                        );
                        for start in refs {
                            if start.structure.name == structure.name {
                                start.place_in_chunk(region, &ctx, &mut random, &chunk_bb, cx, cz);
                            }
                        }
                    }
                    structure_index += 1;
                }
            }
            if step >= feature_steps.len() {
                continue;
            }
            let step_features = feature_steps[step];
            let mut possible = BTreeSet::new();
            for &biome in possible_biomes {
                if let Some(biome_steps) = biome_steps.get(biome as usize) {
                    if let Some(list) = biome_steps.get(step) {
                        for &pos in list.iter() {
                            if (pos as usize) < step_features.len() {
                                possible.insert(pos);
                            }
                        }
                    }
                }
            }
            for local_idx in possible {
                let global_idx = step_features[local_idx as usize] as usize;
                random.set_feature_seed(decoration_seed, local_idx as i32, step as i32);
                let placed = &registry.placed[global_idx];
                let _ = place_placed_feature(
                    placed,
                    registry,
                    region,
                    &mut random,
                    origin,
                    Some(global_idx),
                    &registry.info_noise,
                );
            }
        }
    }

    fn ensure_feature_registry(&mut self) {
        if self.cache.feature_registry.is_none() {
            self.cache.feature_registry = Some(FeatureRegistry::load());
        }
    }

    fn decorate_features_center(&mut self, cx: i32, cz: i32, chunk: &mut Chunk<NETHER_SECTIONS>) {
        self.ensure_feature_registry();
        let mut region = self.build_feature_region(cx, cz, chunk);
        let order = [
            (-1, -1),
            (-1, 0),
            (-1, 1),
            (0, -1),
            (0, 0),
            (0, 1),
            (1, -1),
            (1, 0),
            (1, 1),
        ];
        let mut refs_by_center: BTreeMap<(i32, i32), Vec<Rc<StructureStart>>> = BTreeMap::new();
        if self.structures_enabled {
            for &(dx, dz) in &order {
                let center_cx = cx + dx;
                let center_cz = cz + dz;
                refs_by_center.insert(
                    (center_cx, center_cz),
                    self.structure_references_for(center_cx, center_cz),
                );
            }
        }
        let structure_registry = if self.structures_enabled {
            self.structures.as_ref()
        } else {
            None
        };
        for &(dx, dz) in &order {
            let center_cx = cx + dx;
            let center_cz = cz + dz;
            region.center_cx = center_cx;
            region.center_cz = center_cz;
            let region_factory = region
                .main_random_factory
                .from_hash_of("minecraft:worldgen_region_random")
                .fork_positional();
            region.level_random = region_factory.at(center_cx * 16, 0, center_cz * 16);
            let possible = self.possible_biomes_for(center_cx, center_cz);
            let refs = refs_by_center
                .get(&(center_cx, center_cz))
                .map(|v| v.as_slice());
            self.apply_biome_decoration(
                &mut region,
                center_cx,
                center_cz,
                &possible,
                refs,
                structure_registry,
            );
        }
        for dx in -1..=1 {
            for dz in -1..=1 {
                crate::postprocess::run_post_processing(&mut region, cx + dx, cz + dz);
            }
        }
        if let Some(rc) = region.chunks.remove(&(cx, cz)) {
            *chunk = rc.chunk;
        }
    }

    pub(crate) fn gen(&mut self, chunk_x: i32, chunk_z: i32) -> Chunk<NETHER_SECTIONS> {
        self.gen_until(chunk_x, chunk_z, crate::generator::GenerationPhase::Full)
    }

    fn gen_until(
        &mut self,
        chunk_x: i32,
        chunk_z: i32,
        phase: crate::generator::GenerationPhase,
    ) -> Chunk<NETHER_SECTIONS> {
        let mut chunk = Chunk::with_min_y(self.chunk_min_y);
        let pos = ChunkPos::new(chunk_x, chunk_z);
        for p in crate::generator::GenerationPhase::ALL {
            if p > phase {
                break;
            }
            self.generate_phase(pos, p, &mut chunk);
        }
        chunk
    }

    fn generate_phase(
        &mut self,
        pos: ChunkPos,
        phase: crate::generator::GenerationPhase,
        chunk: &mut Chunk<NETHER_SECTIONS>,
    ) {
        use crate::generator::GenerationPhase;
        match phase {
            GenerationPhase::StructureStarts => {
                self.ensure_structure_starts(pos.x, pos.z);
            }
            GenerationPhase::StructureReferences => {
                let _ = self.structure_references_for(pos.x, pos.z);
            }
            GenerationPhase::NoiseBiomes => {
                self.noise_biome_chunk(pos.x, pos.z);
            }
            GenerationPhase::Biomes => {
                for dx in -1..=1 {
                    for dz in -1..=1 {
                        self.noise_biome_chunk(pos.x + dx, pos.z + dz);
                    }
                }
            }
            GenerationPhase::Terrain => {
                let entry = self.terrain_entry(pos.x, pos.z);
                *chunk = entry.chunk;
                self.cache.terrain_marks.insert(pos, entry.marks);
            }
            GenerationPhase::Features => {
                self.decorate_features_center(pos.x, pos.z, chunk);
            }
            GenerationPhase::Full => {}
        }
    }
}

pub struct NetherGenerator {
    inner: NoiseDimensionGenerator,
}

impl NetherGenerator {
    pub fn new(seed: i64) -> Self {
        Self::new_with_structures(seed, true)
    }
    pub fn new_with_structures(seed: i64, structures_enabled: bool) -> Self {
        Self {
            inner: NoiseDimensionGenerator::new(
                crate::feature::region::DimensionKind::Nether,
                seed,
                structures_enabled,
            ),
        }
    }
    pub fn set_structures_enabled(&mut self, enabled: bool) {
        self.inner.set_structures_enabled(enabled);
    }
    pub fn seed(&self) -> i64 {
        self.inner.seed
    }
    pub fn noise_biome_chunk(&mut self, cx: i32, cz: i32) -> &NoiseBiomeChunk {
        self.inner.noise_biome_chunk(cx, cz)
    }
    pub fn noise_biome_at_quart(&mut self, qx: i32, qy: i32, qz: i32) -> u16 {
        self.inner.noise_biome_at_quart(qx, qy, qz)
    }
    pub fn gen(&mut self, cx: i32, cz: i32) -> Chunk<NETHER_SECTIONS> {
        self.inner.gen(cx, cz)
    }
    pub fn generate(&mut self, cx: i32, cz: i32) -> Chunk<NETHER_SECTIONS> {
        self.gen(cx, cz)
    }
    pub fn gen_until(
        &mut self,
        cx: i32,
        cz: i32,
        phase: crate::generator::GenerationPhase,
    ) -> Chunk<NETHER_SECTIONS> {
        self.inner.gen_until(cx, cz, phase)
    }
    pub fn gen_noise_biomes(&mut self, cx: i32, cz: i32) -> Chunk<NETHER_SECTIONS> {
        WorldGenerator::<NETHER_SECTIONS>::gen_noise_biomes(self, cx, cz)
    }
    pub fn gen_biomes(
        &mut self,
        cx: i32,
        cz: i32,
        chunk: Chunk<NETHER_SECTIONS>,
    ) -> Chunk<NETHER_SECTIONS> {
        WorldGenerator::<NETHER_SECTIONS>::gen_biomes(self, cx, cz, chunk)
    }
    pub fn gen_terrain(
        &mut self,
        cx: i32,
        cz: i32,
        chunk: Chunk<NETHER_SECTIONS>,
    ) -> Chunk<NETHER_SECTIONS> {
        WorldGenerator::<NETHER_SECTIONS>::gen_terrain(self, cx, cz, chunk)
    }
    pub fn gen_features(
        &mut self,
        cx: i32,
        cz: i32,
        chunk: Chunk<NETHER_SECTIONS>,
    ) -> Chunk<NETHER_SECTIONS> {
        WorldGenerator::<NETHER_SECTIONS>::gen_features(self, cx, cz, chunk)
    }
}

impl WorldGenerator<NETHER_SECTIONS> for NetherGenerator {
    type Cache = NoiseDimensionCache;
    fn cache(&self) -> &Self::Cache {
        &self.inner.cache
    }
    fn cache_mut(&mut self) -> &mut Self::Cache {
        &mut self.inner.cache
    }
    fn min_y(&self) -> i32 {
        NETHER_MIN_Y
    }
    fn generate_phase(
        &mut self,
        pos: ChunkPos,
        phase: crate::generator::GenerationPhase,
        chunk: &mut Chunk<NETHER_SECTIONS>,
    ) {
        self.inner.generate_phase(pos, phase, chunk);
    }
}

pub struct EndGenerator {
    inner: NoiseDimensionGenerator,
}

impl EndGenerator {
    pub fn new(seed: i64) -> Self {
        Self::new_with_structures(seed, true)
    }
    pub fn new_with_structures(seed: i64, structures_enabled: bool) -> Self {
        Self {
            inner: NoiseDimensionGenerator::new(
                crate::feature::region::DimensionKind::End,
                seed,
                structures_enabled,
            ),
        }
    }
    pub fn set_structures_enabled(&mut self, enabled: bool) {
        self.inner.set_structures_enabled(enabled);
    }
    pub fn seed(&self) -> i64 {
        self.inner.seed
    }
    pub fn noise_biome_chunk(&mut self, cx: i32, cz: i32) -> &NoiseBiomeChunk {
        self.inner.noise_biome_chunk(cx, cz)
    }
    pub fn noise_biome_at_quart(&mut self, qx: i32, qy: i32, qz: i32) -> u16 {
        self.inner.noise_biome_at_quart(qx, qy, qz)
    }
    pub fn gen(&mut self, cx: i32, cz: i32) -> Chunk<NETHER_SECTIONS> {
        self.inner.gen(cx, cz)
    }
    pub fn generate(&mut self, cx: i32, cz: i32) -> Chunk<NETHER_SECTIONS> {
        self.gen(cx, cz)
    }
    pub fn gen_until(
        &mut self,
        cx: i32,
        cz: i32,
        phase: crate::generator::GenerationPhase,
    ) -> Chunk<NETHER_SECTIONS> {
        self.inner.gen_until(cx, cz, phase)
    }
    pub fn gen_noise_biomes(&mut self, cx: i32, cz: i32) -> Chunk<NETHER_SECTIONS> {
        WorldGenerator::<NETHER_SECTIONS>::gen_noise_biomes(self, cx, cz)
    }
    pub fn gen_biomes(
        &mut self,
        cx: i32,
        cz: i32,
        chunk: Chunk<NETHER_SECTIONS>,
    ) -> Chunk<NETHER_SECTIONS> {
        WorldGenerator::<NETHER_SECTIONS>::gen_biomes(self, cx, cz, chunk)
    }
    pub fn gen_terrain(
        &mut self,
        cx: i32,
        cz: i32,
        chunk: Chunk<NETHER_SECTIONS>,
    ) -> Chunk<NETHER_SECTIONS> {
        WorldGenerator::<NETHER_SECTIONS>::gen_terrain(self, cx, cz, chunk)
    }
    pub fn gen_features(
        &mut self,
        cx: i32,
        cz: i32,
        chunk: Chunk<NETHER_SECTIONS>,
    ) -> Chunk<NETHER_SECTIONS> {
        WorldGenerator::<NETHER_SECTIONS>::gen_features(self, cx, cz, chunk)
    }
}

impl WorldGenerator<NETHER_SECTIONS> for EndGenerator {
    type Cache = NoiseDimensionCache;
    fn cache(&self) -> &Self::Cache {
        &self.inner.cache
    }
    fn cache_mut(&mut self) -> &mut Self::Cache {
        &mut self.inner.cache
    }
    fn min_y(&self) -> i32 {
        END_MIN_Y
    }
    fn generate_phase(
        &mut self,
        pos: ChunkPos,
        phase: crate::generator::GenerationPhase,
        chunk: &mut Chunk<NETHER_SECTIONS>,
    ) {
        self.inner.generate_phase(pos, phase, chunk);
    }
}
