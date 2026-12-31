//! Biome parameter lookup, biome zooming and biome climate helpers.

use alloc::vec::Vec;

use crate::generated::biomes::{biome_id, BiomeDef, BIOMES};
use crate::math::{
    clamp_f64, clamp_i32, get_seed, lcg_next, mth_floor_f64, square_f64, LegacyRandom,
};
use crate::noise::{NoiseStack, SimplexNoise};

const BIOME_PARAMS: &[u8] = include_bytes!("../data/biome_params.bin");
const BIOME_PARAMS_NETHER: &[u8] = include_bytes!("../data/biome_params_nether.bin");

#[derive(Clone, Copy)]
pub struct ParameterPoint {
    biome: u16,
    /// min/max of temperature, humidity, continentalness, erosion, depth, weirdness
    params: [[i32; 2]; 6],
    offset: i32,
}

#[allow(dead_code)]
impl ParameterPoint {
    #[inline]
    fn param_distance(&self, dim: usize, target: i64) -> i64 {
        let min = self.params[dim][0] as i64;
        let max = self.params[dim][1] as i64;
        let above = target - max + 1;
        let below = min - target;
        if above > 0 {
            above
        } else if below > 0 {
            below
        } else {
            0
        }
    }

    pub(crate) fn fitness(&self, target: &[i64; 6]) -> i64 {
        let mut sum = 0i64;
        for (d, &t) in target.iter().enumerate() {
            let dist = self.param_distance(d, t);
            sum = sum.wrapping_add(dist.wrapping_mul(dist));
        }
        let off = self.offset as i64;
        sum.wrapping_add(off.wrapping_mul(off))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub struct Param {
    min: i64,
    max: i64,
}

impl Param {
    fn point(v: i64) -> Self {
        Self { min: v, max: v }
    }
    fn span(self, other: Option<Param>) -> Param {
        match other {
            None => self,
            Some(o) => Param {
                min: self.min.min(o.min),
                max: self.max.max(o.max),
            },
        }
    }
    fn distance(&self, target: i64) -> i64 {
        let above = target - self.max + 1;
        let below = self.min - target;
        if above > 0 {
            above
        } else if below > 0 {
            below
        } else {
            0
        }
    }
}

struct RNode {
    space: [Param; 7],
    leaf_biome: Option<u16>,
    children: Vec<usize>,
}

pub struct RTree {
    nodes: Vec<RNode>,
    root: usize,
    last_result: core::cell::RefCell<Option<usize>>,
}

impl RTree {
    fn point_space(point: &ParameterPoint) -> [Param; 7] {
        let mut space = [Param::default(); 7];
        for d in 0..6 {
            space[d] = Param {
                min: point.params[d][0] as i64,
                max: point.params[d][1] as i64,
            };
        }
        space[6] = Param::point(point.offset as i64);
        space
    }

    fn build_space(nodes: &[RNode], children: &[usize]) -> [Param; 7] {
        let mut bounds: [Option<Param>; 7] = [None; 7];
        for &child in children {
            for d in 0..7 {
                bounds[d] = Some(nodes[child].space[d].span(bounds[d]));
            }
        }
        core::array::from_fn(|d| bounds[d].unwrap())
    }

    fn center(param: &Param) -> i64 {
        (param.min + param.max) / 2
    }

    fn sort_nodes(
        nodes: &[RNode],
        list: &mut [usize],
        dimensions: usize,
        dimension: usize,
        absolute: bool,
    ) {
        list.sort_by(|&a, &b| {
            for d in 0..dimensions {
                let dim = (dimension + d) % dimensions;
                let ca = Self::center(&nodes[a].space[dim]);
                let cb = Self::center(&nodes[b].space[dim]);
                let va = if absolute { ca.wrapping_abs() } else { ca };
                let vb = if absolute { cb.wrapping_abs() } else { cb };
                match va.cmp(&vb) {
                    core::cmp::Ordering::Equal => {}
                    other => return other,
                }
            }
            core::cmp::Ordering::Equal
        });
    }

    fn cost(space: &[Param; 7]) -> i64 {
        let mut result = 0i64;
        for param in space {
            result = result.wrapping_add((param.max - param.min).wrapping_abs());
        }
        result
    }

    fn bucketize(nodes: &[RNode], list: &[usize], children_per_node: usize) -> Vec<Vec<usize>> {
        let expected_children_count = libm::pow(
            children_per_node as f64,
            libm::floor(libm::log(list.len() as f64 - 0.01) / libm::log(children_per_node as f64)),
        ) as usize;
        let mut buckets = Vec::new();
        let mut children = Vec::new();
        for (i, &child) in list.iter().enumerate() {
            children.push(child);
            let _ = i;
            if children.len() >= expected_children_count {
                buckets.push(children);
                children = Vec::new();
            }
        }
        if !children.is_empty() {
            buckets.push(children);
        }
        let _ = nodes;
        buckets
    }

    fn build(
        nodes: &mut Vec<RNode>,
        children: Vec<usize>,
        children_per_node: usize,
        dimensions: usize,
    ) -> usize {
        if children.len() == 1 {
            return children[0];
        }
        if children.len() <= children_per_node {
            let mut children = children;
            children.sort_by_key(|&child| {
                let mut total = 0i64;
                for param in &nodes[child].space[..dimensions] {
                    let center = Self::center(param);
                    total = total.wrapping_add(center.wrapping_abs());
                }
                total
            });
            let space = Self::build_space(nodes, &children);
            let id = nodes.len();
            nodes.push(RNode {
                space,
                leaf_biome: None,
                children,
            });
            return id;
        }
        let mut min_cost = i64::MAX;
        let mut min_dimension = 0usize;
        let mut min_buckets: Vec<Vec<usize>> = Vec::new();
        let mut working = children;
        for d in 0..dimensions {
            Self::sort_nodes(nodes, &mut working[..], dimensions, d, false);
            let buckets = Self::bucketize(nodes, &working, children_per_node);
            let mut total_cost = 0i64;
            for bucket in &buckets {
                let space = Self::build_space(nodes, bucket);
                total_cost = total_cost.wrapping_add(Self::cost(&space));
            }
            if min_cost > total_cost {
                min_cost = total_cost;
                min_dimension = d;
                min_buckets = buckets;
            }
        }
        // Sort bucket list itself by the chosen dimension (absolute centers).
        min_buckets.sort_by(|a, b| {
            let sa = Self::build_space(nodes, a);
            let sb = Self::build_space(nodes, b);
            for d in 0..dimensions {
                let dim = (min_dimension + d) % dimensions;
                let ca = Self::center(&sa[dim]).wrapping_abs();
                let cb = Self::center(&sb[dim]).wrapping_abs();
                match ca.cmp(&cb) {
                    core::cmp::Ordering::Equal => {}
                    other => return other,
                }
            }
            core::cmp::Ordering::Equal
        });
        let new_children: Vec<usize> = min_buckets
            .into_iter()
            .map(|bucket| Self::build(nodes, bucket, children_per_node, dimensions))
            .collect();
        let space = Self::build_space(nodes, &new_children);
        let id = nodes.len();
        nodes.push(RNode {
            space,
            leaf_biome: None,
            children: new_children,
        });
        id
    }

    fn node_distance(&self, node: usize, target: &[i64; 7]) -> i64 {
        let mut distance = 0i64;
        for d in 0..7 {
            let v = self.nodes[node].space[d].distance(target[d]);
            distance = distance.wrapping_add(v.wrapping_mul(v));
        }
        distance
    }

    fn search(&self, node: usize, target: &[i64; 7], candidate: Option<usize>) -> usize {
        if self.nodes[node].leaf_biome.is_some() {
            return node;
        }
        let mut min_distance = match candidate {
            Some(c) => self.node_distance(c, target),
            None => i64::MAX,
        };
        let mut closest = candidate;
        // Copy child ids to avoid borrowing issues (search does not mutate).
        let children = self.nodes[node].children.clone();
        for child in children {
            let child_distance = self.node_distance(child, target);
            if min_distance > child_distance {
                let leaf = self.search(child, target, closest);
                let leaf_distance = if child == leaf {
                    child_distance
                } else {
                    self.node_distance(leaf, target)
                };
                if min_distance > leaf_distance {
                    min_distance = leaf_distance;
                    closest = Some(leaf);
                }
            }
        }
        closest.expect("RTree search has a leaf")
    }

    fn find(&self, target: &[i64; 7]) -> u16 {
        let previous = *self.last_result.borrow();
        let leaf = self.search(self.root, target, previous);
        self.last_result.replace(Some(leaf));
        self.nodes[leaf].leaf_biome.expect("leaf biome")
    }
}

pub struct BiomeParameters {
    points: Vec<ParameterPoint>,
    tree: RTree,
}

#[allow(dead_code)]
impl BiomeParameters {
    pub(crate) fn load() -> Self {
        Self::load_bytes(BIOME_PARAMS, 7595)
    }

    pub(crate) fn load_nether() -> Self {
        Self::load_bytes(BIOME_PARAMS_NETHER, 5)
    }

    pub(crate) fn empty() -> Self {
        Self {
            points: Vec::new(),
            tree: RTree {
                nodes: alloc::vec![RNode {
                    space: [Param::default(); 7],
                    leaf_biome: Some(0),
                    children: Vec::new(),
                }],
                root: 0,
                last_result: core::cell::RefCell::new(None),
            },
        }
    }

    fn load_bytes(bytes: &[u8], capacity: usize) -> Self {
        let mut points = Vec::with_capacity(capacity);
        let mut pos = 0usize;
        let count = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize;
        pos += 4;
        for _ in 0..count {
            let biome = u16::from_le_bytes([bytes[pos], bytes[pos + 1]]);
            pos += 2;
            let mut params = [[0i32; 2]; 6];
            for pair in &mut params {
                pair[0] = i32::from_le_bytes([
                    bytes[pos],
                    bytes[pos + 1],
                    bytes[pos + 2],
                    bytes[pos + 3],
                ]);
                pos += 4;
                pair[1] = i32::from_le_bytes([
                    bytes[pos],
                    bytes[pos + 1],
                    bytes[pos + 2],
                    bytes[pos + 3],
                ]);
                pos += 4;
            }
            let offset =
                i32::from_le_bytes([bytes[pos], bytes[pos + 1], bytes[pos + 2], bytes[pos + 3]]);
            pos += 4;
            points.push(ParameterPoint {
                biome,
                params,
                offset,
            });
        }
        let mut nodes: Vec<RNode> = Vec::new();
        let mut leaves = Vec::with_capacity(points.len());
        for point in &points {
            let id = nodes.len();
            let space = RTree::point_space(point);
            nodes.push(RNode {
                space,
                leaf_biome: Some(point.biome),
                children: Vec::new(),
            });
            leaves.push(id);
        }
        let root = RTree::build(&mut nodes, leaves, 19, 7);
        Self {
            points,
            tree: RTree {
                nodes,
                root,
                last_result: core::cell::RefCell::new(None),
            },
        }
    }

    pub(crate) fn possible_biomes(&self) -> Vec<u16> {
        let mut set = alloc::collections::BTreeSet::new();
        for p in &self.points {
            set.insert(p.biome);
        }
        set.into_iter().collect()
    }

    pub(crate) fn find_biome(&self, target: &[i64; 6]) -> u16 {
        let arr = [
            target[0], target[1], target[2], target[3], target[4], target[5], 0,
        ];
        self.tree.find(&arr)
    }

    pub(crate) fn find_biome_brute_force(&self, target: &[i64; 6]) -> u16 {
        let mut best_fitness = self.points[0].fitness(target);
        let mut best = self.points[0].biome;
        for p in self.points.iter().skip(1) {
            let f = p.fitness(target);
            if f < best_fitness {
                best_fitness = f;
                best = p.biome;
            }
        }
        best
    }
}

/// `Climate.quantizeCoord(float)`.
#[inline]
fn quantize_coord(coord: f32) -> i64 {
    (coord * 10000.0f32) as i64
}

/// `Climate.target(...)`.
pub(crate) fn climate_target(
    temperature: f32,
    humidity: f32,
    continentalness: f32,
    erosion: f32,
    depth: f32,
    weirdness: f32,
) -> [i64; 6] {
    [
        quantize_coord(temperature),
        quantize_coord(humidity),
        quantize_coord(continentalness),
        quantize_coord(erosion),
        quantize_coord(depth),
        quantize_coord(weirdness),
    ]
}

pub struct BiomeClimateNoises {
    temperature_noise: SimplexNoise,
    frozen_temperature_noise: NoiseStack,
    biome_info_noise: SimplexNoise,
}

impl BiomeClimateNoises {
    pub(crate) fn new() -> Self {
        let mut temp_random = LegacyRandom::new(1234);
        let temperature_noise = SimplexNoise::new(&mut temp_random, true);
        let mut frozen_random = LegacyRandom::new(3456);
        let frozen_temperature_noise = NoiseStack::builder()
            .add_simplex(SimplexNoise::new(&mut frozen_random, true), 1.0, 0.14285715)
            .add_simplex(SimplexNoise::new(&mut frozen_random, true), 0.5, 0.2857143)
            .add_simplex(SimplexNoise::new(&mut frozen_random, true), 0.25, 0.5714286)
            .build();
        let mut info_random = LegacyRandom::new(2345);
        let biome_info_noise = SimplexNoise::new(&mut info_random, true);
        Self {
            temperature_noise,
            frozen_temperature_noise,
            biome_info_noise,
        }
    }

    fn modified_temperature(&self, biome: &BiomeDef, x: i32, z: i32) -> f32 {
        if !biome.frozen_temperature_modifier {
            return biome.temperature;
        }
        let large = (self
            .frozen_temperature_noise
            .get_2d(x as f64 * 0.05, z as f64 * 0.05)
            * 7.0f32) as f64;
        let edge = self.biome_info_noise.get_2d(x as f64 * 0.2, z as f64 * 0.2) as f64;
        let ice_patches = large + edge;
        if ice_patches < 0.3 {
            let small = self
                .biome_info_noise
                .get_2d(x as f64 * 0.09, z as f64 * 0.09) as f64;
            if small < 0.8 {
                return 0.2;
            }
        }
        biome.temperature
    }

    fn height_adjusted_temperature(
        &self,
        biome: &BiomeDef,
        x: i32,
        y: i32,
        z: i32,
        sea_level: i32,
    ) -> f32 {
        let adjusted = self.modified_temperature(biome, x, z);
        let snow_level = sea_level + 17;
        if y > snow_level {
            let v = self
                .temperature_noise
                .get_2d((x as f32 / 8.0f32) as f64, (z as f32 / 8.0f32) as f64)
                * 8.0f32;
            adjusted - ((v + (y - snow_level) as f32) * 0.05f32 / 40.0f32)
        } else {
            adjusted
        }
    }

    #[allow(clippy::neg_cmp_op_on_partial_ord)]
    pub(crate) fn cold_enough_to_snow(
        &self,
        biome_id: u16,
        x: i32,
        y: i32,
        z: i32,
        sea_level: i32,
    ) -> bool {
        let biome = &BIOMES[biome_id as usize];
        !(self.height_adjusted_temperature(biome, x, y, z, sea_level) >= 0.15)
    }

    pub(crate) fn melt_iceberg_slightly(
        &self,
        biome_id: u16,
        x: i32,
        y: i32,
        z: i32,
        sea_level: i32,
    ) -> bool {
        let biome = &BIOMES[biome_id as usize];
        self.height_adjusted_temperature(biome, x, y, z, sea_level) > 0.1
    }
}

impl Default for BiomeClimateNoises {
    fn default() -> Self {
        Self::new()
    }
}

/// Biome zoom data for one chunk (`CachedChunkBiomeResolver`).
#[allow(dead_code)]
pub(crate) struct BiomeZoom {
    zoom_seed: i64,
    min_quart_x: i32,
    min_quart_y: i32,
    min_quart_z: i32,
    y_size: i32,
}

impl BiomeZoom {
    pub(crate) fn new(chunk_x: i32, chunk_z: i32, world_seed: i64) -> Self {
        Self::new_with_bounds(chunk_x, chunk_z, world_seed, -64, 384)
    }

    pub(crate) fn new_with_bounds(
        chunk_x: i32,
        chunk_z: i32,
        world_seed: i64,
        min_y: i32,
        height: i32,
    ) -> Self {
        let zoom_seed = crate::math::obfuscate_seed(world_seed);
        Self {
            zoom_seed,
            min_quart_x: chunk_x * 4 - 1,
            min_quart_y: min_y / 4 - 1,
            min_quart_z: chunk_z * 4 - 1,
            y_size: height / 4 + 2,
        }
    }

    fn prepare_fiddle_seed(seed: i64, x: i32, y: i32, z: i32) -> i64 {
        let mut s = lcg_next(seed, x as i64);
        s = lcg_next(s, y as i64);
        s = lcg_next(s, z as i64);
        s = lcg_next(s, x as i64);
        s = lcg_next(s, y as i64);
        lcg_next(s, z as i64)
    }

    fn next_fiddle_seed(seed: i64, fiddle_seed: i64) -> i64 {
        lcg_next(fiddle_seed, seed)
    }

    fn get_fiddle(rval: i64) -> f64 {
        let rem = (rval >> 24).rem_euclid(1024);
        let uniform = rem as f64 / 1024.0;
        (uniform - 0.5) * 0.9
    }

    fn fiddled_distance(
        &self,
        quart_x: i32,
        quart_y: i32,
        quart_z: i32,
        dx: f64,
        dy: f64,
        dz: f64,
    ) -> f64 {
        let mut s = Self::prepare_fiddle_seed(self.zoom_seed, quart_x, quart_y, quart_z);
        let fx = Self::get_fiddle(s);
        s = Self::next_fiddle_seed(self.zoom_seed, s);
        let fy = Self::get_fiddle(s);
        s = Self::next_fiddle_seed(self.zoom_seed, s);
        let fz = Self::get_fiddle(s);
        square_f64(dx + fx) + square_f64(dy + fy) + square_f64(dz + fz)
    }

    /// Computes the zoomed biome for a block position using a noise biome lookup.
    pub(crate) fn get_biome<F>(&self, x: i32, y: i32, z: i32, mut noise_biome: F) -> u16
    where
        F: FnMut(i32, i32, i32) -> u16,
    {
        let abs_x = x - 2;
        let abs_y = y - 2;
        let abs_z = z - 2;
        let parent_x = (abs_x >> 2) - self.min_quart_x;
        let parent_y = (abs_y >> 2) - self.min_quart_y;
        let parent_z = (abs_z >> 2) - self.min_quart_z;
        let frac_x = (abs_x & 3) as f64 / 4.0;
        let frac_y = (abs_y & 3) as f64 / 4.0;
        let frac_z = (abs_z & 3) as f64 / 4.0;
        let mut min_i = 0usize;
        let mut min_dist = f64::INFINITY;
        for i in 0..8 {
            let x_even = (i & 4) == 0;
            let y_even = (i & 2) == 0;
            let z_even = (i & 1) == 0;
            let corner_x = if x_even { parent_x } else { parent_x + 1 };
            let corner_y = if y_even { parent_y } else { parent_y + 1 };
            let corner_z = if z_even { parent_z } else { parent_z + 1 };
            let dx = if x_even { frac_x } else { frac_x - 1.0 };
            let dy = if y_even { frac_y } else { frac_y - 1.0 };
            let dz = if z_even { frac_z } else { frac_z - 1.0 };
            let next = self.fiddled_distance(
                self.min_quart_x + corner_x,
                self.min_quart_y + corner_y,
                self.min_quart_z + corner_z,
                dx,
                dy,
                dz,
            );
            if min_dist > next {
                min_i = i;
                min_dist = next;
            }
        }
        let bx = if (min_i & 4) == 0 {
            parent_x
        } else {
            parent_x + 1
        };
        let by = if (min_i & 2) == 0 {
            parent_y
        } else {
            parent_y + 1
        };
        let bz = if (min_i & 1) == 0 {
            parent_z
        } else {
            parent_z + 1
        };
        noise_biome(
            self.min_quart_x + bx,
            self.min_quart_y + by,
            self.min_quart_z + bz,
        )
    }
}

/// Biome lookup helpers for a single biome id.
pub(crate) fn biome_def(id: u16) -> &'static BiomeDef {
    &BIOMES[id as usize]
}

pub(crate) fn biome_id_by_name(name: &str) -> Option<u16> {
    biome_id(name)
}

/// Java `Math.max`/`clamp` helper for biome seed helpers.
#[allow(dead_code)]
pub fn clamp_long(v: i64, min: i32, max: i32) -> i32 {
    clamp_i32(v as i32, min, max)
}

#[allow(dead_code)]
fn _unused_helpers(x: i32, z: i32) -> i64 {
    get_seed(x, 0, z).wrapping_add(mth_floor_f64(clamp_f64(x as f64, -1.0, 1.0)) as i64)
}
