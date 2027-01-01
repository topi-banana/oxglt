//! Worldgen region, heightmaps and biome resolution for the feature phase.

use alloc::collections::BTreeMap;
use alloc::vec;
use alloc::vec::Vec;

use oxglt_core::chunk::Chunk;
use oxglt_util::blockstate::BlockState;
use oxglt_util::pos::BlockPos;

use crate::blocks::{self, FluidState};
use crate::math::WorldgenRandom;
use crate::math::{
    clamp_i32, floor_div_i32, lcg_next, square_f64, Direction, LegacyRandom, PositionalRandom,
    PositionalRandomFactory,
};
use crate::postprocess::PostProcessMarks;

#[allow(dead_code)]
pub(crate) const OVERWORLD_MIN_Y: i32 = -64;
#[allow(dead_code)]
pub(crate) const OVERWORLD_HEIGHT: i32 = 384;
#[allow(dead_code)]
pub(crate) const OVERWORLD_MAX_Y: i32 = OVERWORLD_MIN_Y + OVERWORLD_HEIGHT - 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pos {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) z: i32,
}

#[allow(dead_code)]
impl Pos {
    pub(crate) const fn new(x: i32, y: i32, z: i32) -> Self {
        Self { x, y, z }
    }
    pub(crate) const fn offset(self, x: i32, y: i32, z: i32) -> Self {
        Self::new(self.x + x, self.y + y, self.z + z)
    }
    pub(crate) const fn relative(self, d: Direction) -> Self {
        Self::new(
            self.x + d.step_x(),
            self.y + d.step_y(),
            self.z + d.step_z(),
        )
    }
    pub(crate) const fn above(self) -> Self {
        self.offset(0, 1, 0)
    }
    pub(crate) const fn below(self) -> Self {
        self.offset(0, -1, 0)
    }
    pub(crate) const fn west(self) -> Self {
        self.offset(-1, 0, 0)
    }
    pub(crate) const fn east(self) -> Self {
        self.offset(1, 0, 0)
    }
    pub(crate) const fn north(self) -> Self {
        self.offset(0, 0, -1)
    }
    pub(crate) const fn south(self) -> Self {
        self.offset(0, 0, 1)
    }
    pub(crate) const fn above_n(self, n: i32) -> Self {
        self.offset(0, n, 0)
    }
    pub(crate) const fn below_n(self, n: i32) -> Self {
        self.offset(0, -n, 0)
    }
    pub(crate) const fn west_n(self, n: i32) -> Self {
        self.offset(-n, 0, 0)
    }
    pub(crate) const fn east_n(self, n: i32) -> Self {
        self.offset(n, 0, 0)
    }
    pub(crate) const fn north_n(self, n: i32) -> Self {
        self.offset(0, 0, -n)
    }
    pub(crate) const fn south_n(self, n: i32) -> Self {
        self.offset(0, 0, n)
    }
    pub(crate) fn to_util(self) -> BlockPos {
        BlockPos::new(self.x, self.y, self.z)
    }
    pub(crate) fn dist_sqr(self, o: Pos) -> i32 {
        let dx = self.x - o.x;
        let dy = self.y - o.y;
        let dz = self.z - o.z;
        dx * dx + dy * dy + dz * dz
    }
    pub(crate) fn dist_sqr_f64(self, o: Pos) -> f64 {
        let dx = (self.x - o.x) as f64;
        let dy = (self.y - o.y) as f64;
        let dz = (self.z - o.z) as f64;
        dx * dx + dy * dy + dz * dz
    }
    pub(crate) fn dist_manhattan(self, o: Pos) -> i32 {
        (self.x - o.x).abs() + (self.y - o.y).abs() + (self.z - o.z).abs()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(usize)]
pub enum HeightmapType {
    WorldSurfaceWg = 0,
    WorldSurface = 1,
    OceanFloorWg = 2,
    OceanFloor = 3,
    MotionBlocking = 4,
    MotionBlockingNoLeaves = 5,
}

impl HeightmapType {
    const ALL: [HeightmapType; 6] = [
        HeightmapType::WorldSurfaceWg,
        HeightmapType::WorldSurface,
        HeightmapType::OceanFloorWg,
        HeightmapType::OceanFloor,
        HeightmapType::MotionBlocking,
        HeightmapType::MotionBlockingNoLeaves,
    ];
    pub(crate) fn from_name(name: &str) -> Self {
        match name {
            "WORLD_SURFACE_WG" => HeightmapType::WorldSurfaceWg,
            "WORLD_SURFACE" => HeightmapType::WorldSurface,
            "OCEAN_FLOOR_WG" => HeightmapType::OceanFloorWg,
            "OCEAN_FLOOR" => HeightmapType::OceanFloor,
            "MOTION_BLOCKING" => HeightmapType::MotionBlocking,
            "MOTION_BLOCKING_NO_LEAVES" => HeightmapType::MotionBlockingNoLeaves,
            _ => HeightmapType::MotionBlocking,
        }
    }
    fn is_dynamic(self) -> bool {
        matches!(
            self,
            HeightmapType::WorldSurface
                | HeightmapType::OceanFloor
                | HeightmapType::MotionBlocking
                | HeightmapType::MotionBlockingNoLeaves
        )
    }
}

fn heightmap_predicate(ty: HeightmapType, state: u16) -> bool {
    match ty {
        HeightmapType::WorldSurfaceWg | HeightmapType::WorldSurface => !blocks::is_air(state),
        HeightmapType::OceanFloorWg | HeightmapType::OceanFloor => {
            blocks::is_in_tag(state, "blocks_motion_in_heightmap")
        }
        HeightmapType::MotionBlocking => {
            blocks::is_in_tag(state, "blocks_motion_in_heightmap")
                || !blocks::fluid_state(state).is_empty()
        }
        HeightmapType::MotionBlockingNoLeaves => {
            blocks::is_in_tag(state, "blocks_motion_in_heightmap_no_leaves")
                || !blocks::fluid_state(state).is_empty()
        }
    }
}

pub(crate) struct Heightmaps {
    /// First available Y (`vanilla raw + minY`) for each heightmap type, indexed [type][x + z*16].
    values: [[i32; 256]; 6],
}

#[allow(dead_code)]
impl Heightmaps {
    fn prime<const N: usize>(chunk: &Chunk<N>) -> Self {
        let mut values = [[chunk.min_y(); 256]; 6];
        let min_y = chunk.min_y();
        let max_y = chunk.max_y();
        for z in 0..16 {
            for x in 0..16 {
                let idx = x + z * 16;
                let mut assigned = [false; 6];
                let mut remaining = 6usize;
                for y in (min_y..=max_y).rev() {
                    let state = chunk
                        .get_block_state(BlockPos::new(x, y, z))
                        .map(|s| s.raw())
                        .unwrap_or(0);
                    if state == 0 {
                        continue;
                    }
                    for (ti, ty) in HeightmapType::ALL.iter().enumerate() {
                        if !assigned[ti] && heightmap_predicate(*ty, state) {
                            values[ti][idx as usize] = y + 1;
                            assigned[ti] = true;
                            remaining -= 1;
                        }
                    }
                    if remaining == 0 {
                        break;
                    }
                }
            }
        }
        Self { values }
    }

    fn get_first_available(&self, ty: HeightmapType, x: u16, z: u16) -> i32 {
        self.values[ty as usize][x as usize + z as usize * 16]
    }

    pub(crate) fn copy_from(&mut self, from: HeightmapType, to: HeightmapType) {
        self.values[to as usize] = self.values[from as usize];
    }
}

pub(crate) struct RegionChunk<const N: usize> {
    cx: i32,
    cz: i32,
    pub(crate) chunk: Chunk<N>,
    heightmaps: Heightmaps,
    pub(crate) post_processing: PostProcessMarks<N>,
}

#[allow(dead_code)]
impl<const N: usize> RegionChunk<N> {
    pub(crate) fn new(cx: i32, cz: i32, chunk: Chunk<N>) -> Self {
        let heightmaps = Heightmaps::prime(&chunk);
        Self {
            cx,
            cz,
            chunk,
            heightmaps,
            post_processing: PostProcessMarks::new(),
        }
    }

    fn new_with_marks(
        cx: i32,
        cz: i32,
        chunk: Chunk<N>,
        post_processing: PostProcessMarks<N>,
    ) -> Self {
        let heightmaps = Heightmaps::prime(&chunk);
        Self {
            cx,
            cz,
            chunk,
            heightmaps,
            post_processing,
        }
    }

    fn local_get(&self, lx: i32, y: i32, lz: i32) -> u16 {
        if !(0..16).contains(&lx) || !(0..16).contains(&lz) {
            return 0;
        }
        self.chunk
            .get_block_state(BlockPos::new(lx + self.cx * 16, y, lz + self.cz * 16))
            .map(|s| s.raw())
            .unwrap_or(0)
    }

    pub(crate) fn set_local(&mut self, lx: i32, y: i32, lz: i32, state: u16) {
        if self.chunk.min_y() <= y && y <= self.chunk.max_y() {
            let wx = self.cx * 16 + lx;
            let wz = self.cz * 16 + lz;
            let _ = self
                .chunk
                .set_block_state(BlockPos::new(wx, y, wz), BlockState::new(state));
        }
    }

    fn update_heightmaps(&mut self, lx: i32, y: i32, lz: i32, state: u16) {
        let idx = (lx as usize) + (lz as usize) * 16;
        let min_y = self.chunk.min_y();
        for ty in HeightmapType::ALL {
            if !ty.is_dynamic() {
                continue;
            }
            let first = self.heightmaps.values[ty as usize][idx];
            if y <= first - 2 {
                continue;
            }
            if heightmap_predicate(ty, state) {
                if y >= first {
                    self.heightmaps.values[ty as usize][idx] = y + 1;
                }
            } else if first - 1 == y {
                let mut set = false;
                for yy in (min_y..y).rev() {
                    let below = self.local_get(lx, yy, lz);
                    if heightmap_predicate(ty, below) {
                        self.heightmaps.values[ty as usize][idx] = yy + 1;
                        set = true;
                        break;
                    }
                }
                if !set {
                    self.heightmaps.values[ty as usize][idx] = min_y;
                }
            }
        }
    }
}

/// Precomputed vanilla `CachedChunkBiomeResolver` for a single chunk.
#[derive(Clone)]
pub struct BiomeResolverChunk {
    chunk_x: i32,
    chunk_z: i32,
    min_quart_x: i32,
    min_quart_y: i32,
    min_quart_z: i32,
    y_size: usize,
    min_y: i32,
    height: i32,
    noise: Vec<u16>,
    fiddle: Vec<[f64; 3]>,
}

impl BiomeResolverChunk {
    pub(crate) fn new<F>(chunk_x: i32, chunk_z: i32, seed: i64, noise_fn: F) -> Self
    where
        F: FnMut(i32, i32, i32) -> u16,
    {
        Self::new_with_bounds(chunk_x, chunk_z, seed, -64, 384, noise_fn)
    }

    pub(crate) fn new_fixed(
        chunk_x: i32,
        chunk_z: i32,
        min_y: i32,
        height: i32,
        biome: u16,
    ) -> Self {
        let min_quart_x = chunk_x * 4 - 1;
        let min_quart_y = min_y / 4 - 1;
        let min_quart_z = chunk_z * 4 - 1;
        let y_size = (height / 4 + 2) as usize;
        Self {
            chunk_x,
            chunk_z,
            min_quart_x,
            min_quart_y,
            min_quart_z,
            y_size,
            min_y,
            height,
            noise: vec![biome; 6 * y_size * 6],
            fiddle: vec![[0.0f64; 3]; 6 * y_size * 6],
        }
    }

    pub(crate) fn new_with_bounds<F>(
        chunk_x: i32,
        chunk_z: i32,
        seed: i64,
        min_y: i32,
        height: i32,
        mut noise_fn: F,
    ) -> Self
    where
        F: FnMut(i32, i32, i32) -> u16,
    {
        let min_quart_x = chunk_x * 4 - 1;
        let min_quart_y = min_y / 4 - 1;
        let min_quart_z = chunk_z * 4 - 1;
        let y_size = (height / 4 + 2) as usize;
        let mut noise = vec![0u16; 6 * y_size * 6];
        let mut fiddle = vec![[0.0f64; 3]; 6 * y_size * 6];
        let zoom_seed = crate::math::obfuscate_seed(seed);
        for x in 0..6 {
            for z in 0..6 {
                for y in 0..y_size {
                    let idx = (x * 6 + z) * y_size + y;
                    let qx = min_quart_x + x as i32;
                    let qy = min_quart_y + y as i32;
                    let qz = min_quart_z + z as i32;
                    noise[idx] = noise_fn(qx, qy, qz);
                    let mut fiddle_seed = prepare_fiddle_seed(zoom_seed, qx, qy, qz);
                    let fx = get_fiddle(fiddle_seed);
                    fiddle_seed = next_fiddle_seed(zoom_seed, fiddle_seed);
                    let fy = get_fiddle(fiddle_seed);
                    fiddle_seed = next_fiddle_seed(zoom_seed, fiddle_seed);
                    let fz = get_fiddle(fiddle_seed);
                    fiddle[idx] = [fx, fy, fz];
                }
            }
        }
        Self {
            chunk_x,
            chunk_z,
            min_quart_x,
            min_quart_y,
            min_quart_z,
            y_size,
            min_y,
            height,
            noise,
            fiddle,
        }
    }

    #[inline]
    fn idx(&self, qx: i32, qy: i32, qz: i32) -> usize {
        ((qx * 6 + qz) as usize) * self.y_size + qy as usize
    }

    fn get_biome(&self, x: i32, y: i32, z: i32) -> u16 {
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
            let index = self.idx(corner_x, corner_y, corner_z);
            let f = self.fiddle[index];
            let next = square_f64(dx + f[0]) + square_f64(dy + f[1]) + square_f64(dz + f[2]);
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
        self.noise[self.idx(bx, by, bz)]
    }

    /// Computes all biome ids appearing in this chunk's 16x16x384 block volume.
    pub(crate) fn collect_palette(&self) -> Vec<u16> {
        let mut set = alloc::collections::BTreeSet::new();
        let min_x = self.chunk_x * 16;
        let min_z = self.chunk_z * 16;
        let max_y = self.min_y + self.height - 1;
        for x in 0..16 {
            for z in 0..16 {
                for y in self.min_y..=max_y {
                    set.insert(self.get_biome(min_x + x, y, min_z + z));
                }
            }
        }
        set.into_iter().collect()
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
    let rem = ((rval >> 24).rem_euclid(1024)) as f64;
    let uniform = rem / 1024.0;
    (uniform - 0.5) * 0.9
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DimensionKind {
    Overworld,
    Nether,
    End,
}

pub(crate) struct FeatureRegion<const N: usize> {
    pub(crate) center_cx: i32,
    pub(crate) center_cz: i32,
    pub(crate) min_y: i32,
    pub(crate) height: i32,
    pub(crate) anchor_min_y: i32,
    pub(crate) anchor_height: i32,
    pub(crate) sea_level: i32,
    pub(crate) dimension: DimensionKind,
    /// Fixed-biome superflat worlds use the flat generator's adjusted biome
    /// feature sets rather than the per-dimension tables.
    pub(crate) flat_biome_features: bool,
    pub(crate) seed: i64,
    pub(crate) main_random_factory: PositionalRandomFactory,
    pub(crate) level_random: PositionalRandom,
    pub(crate) chunks: BTreeMap<(i32, i32), RegionChunk<N>>,
    pub(crate) biomes: BTreeMap<(i32, i32), BiomeResolverChunk>,
}

#[allow(dead_code)]
impl<const N: usize> FeatureRegion<N> {
    pub(crate) fn new(center_cx: i32, center_cz: i32, min_y: i32, height: i32) -> Self {
        Self {
            center_cx,
            center_cz,
            min_y,
            height,
            anchor_min_y: min_y,
            anchor_height: height,
            sea_level: 63,
            dimension: DimensionKind::Overworld,
            flat_biome_features: false,
            seed: 0,
            main_random_factory: PositionalRandomFactory::Legacy { seed: 0 },
            level_random: PositionalRandom::Legacy(LegacyRandom::new(0)),
            chunks: BTreeMap::new(),
            biomes: BTreeMap::new(),
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn configure_dimension(
        &mut self,
        dimension: DimensionKind,
        anchor_min_y: i32,
        anchor_height: i32,
        sea_level: i32,
    ) {
        self.dimension = dimension;
        self.anchor_min_y = anchor_min_y;
        self.anchor_height = anchor_height;
        self.sea_level = sea_level;
    }

    pub(crate) fn insert_chunk(&mut self, cx: i32, cz: i32, chunk: Chunk<N>) {
        self.chunks
            .insert((cx, cz), RegionChunk::new(cx, cz, chunk));
    }

    pub(crate) fn insert_chunk_with_marks(
        &mut self,
        cx: i32,
        cz: i32,
        chunk: Chunk<N>,
        marks: PostProcessMarks<N>,
    ) {
        self.chunks
            .insert((cx, cz), RegionChunk::new_with_marks(cx, cz, chunk, marks));
    }

    pub(crate) fn chunk_ref(&self, cx: i32, cz: i32) -> Option<&RegionChunk<N>> {
        self.chunks.get(&(cx, cz))
    }

    pub(crate) fn chunk_mut(&mut self, cx: i32, cz: i32) -> Option<&mut RegionChunk<N>> {
        self.chunks.get_mut(&(cx, cz))
    }

    pub(crate) fn is_inside_build_height(&self, y: i32) -> bool {
        y >= self.min_y && y < self.min_y + self.height
    }

    pub(crate) fn is_within_write_zone(&self, x: i32, z: i32) -> bool {
        let cx = floor_div_i32(x, 16);
        let cz = floor_div_i32(z, 16);
        (cx - self.center_cx).abs() <= 1 && (cz - self.center_cz).abs() <= 1
    }

    pub(crate) fn get_block(&self, x: i32, y: i32, z: i32) -> u16 {
        if !self.is_inside_build_height(y) {
            return 0;
        }
        let cx = floor_div_i32(x, 16);
        let cz = floor_div_i32(z, 16);
        match self.chunks.get(&(cx, cz)) {
            Some(rc) => rc.local_get(x - cx * 16, y, z - cz * 16),
            None => 0,
        }
    }

    pub(crate) fn get_fluid(&self, x: i32, y: i32, z: i32) -> FluidState {
        blocks::fluid_state(self.get_block(x, y, z))
    }

    pub(crate) fn is_empty_block(&self, x: i32, y: i32, z: i32) -> bool {
        blocks::is_air(self.get_block(x, y, z))
    }

    /// `WorldGenRegion.setBlock`: returns whether write was allowed (inside write zone).
    pub(crate) fn set_block(&mut self, x: i32, y: i32, z: i32, state: u16) -> bool {
        self.set_block_with_flags(x, y, z, state, 2)
    }

    pub(crate) fn set_block_with_flags(
        &mut self,
        x: i32,
        y: i32,
        z: i32,
        state: u16,
        flags: u32,
    ) -> bool {
        if !self.is_within_write_zone(x, z) {
            return false;
        }
        if !self.is_inside_build_height(y) {
            return true;
        }
        let cx = floor_div_i32(x, 16);
        let cz = floor_div_i32(z, 16);
        let lx = x - cx * 16;
        let lz = z - cz * 16;
        if let Some(rc) = self.chunks.get_mut(&(cx, cz)) {
            rc.set_local(lx, y, lz, state);
            rc.update_heightmaps(lx, y, lz, state);
        }
        if flags & 16 == 0 {
            let name = blocks::block_name(state);
            let mark = match name {
                "brown_mushroom" | "red_mushroom" => Some((x, y, z)),
                "soul_sand" | "magma_block" => Some((x, y + 1, z)),
                _ => None,
            };
            if let Some((mx, my, mz)) = mark {
                self.mark_pos_coords(mx, my, mz);
            }
        }
        true
    }

    pub(crate) fn set_block_pos(&mut self, pos: Pos, state: u16) -> bool {
        self.set_block_with_flags(pos.x, pos.y, pos.z, state, 2)
    }

    pub(crate) fn set_block_pos_with_flags(&mut self, pos: Pos, state: u16, flags: u32) -> bool {
        self.set_block_with_flags(pos.x, pos.y, pos.z, state, flags)
    }

    pub(crate) fn set_block_pos_no_mark(&mut self, pos: Pos, state: u16) -> bool {
        self.set_block_with_flags(pos.x, pos.y, pos.z, state, 16)
    }

    fn mark_pos_coords(&mut self, x: i32, y: i32, z: i32) {
        if !self.is_inside_build_height(y) {
            return;
        }
        let cx = floor_div_i32(x, 16);
        let cz = floor_div_i32(z, 16);
        let lx = x - cx * 16;
        let lz = z - cz * 16;
        if let Some(rc) = self.chunks.get_mut(&(cx, cz)) {
            rc.post_processing.mark_local(lx, y, lz, self.min_y);
        }
    }

    pub(crate) fn mark_pos(&mut self, pos: Pos) {
        self.mark_pos_coords(pos.x, pos.y, pos.z);
    }

    pub(crate) fn mark_above_for_post_processing(&mut self, place_pos: Pos) {
        let mut pos = place_pos;
        for _ in 0..2 {
            pos.y += 1;
            if blocks::is_air(self.get_block(pos.x, pos.y, pos.z)) {
                return;
            }
            self.mark_pos(pos);
        }
    }

    /// WorldGenRegion.getHeight semantics: returns first available Y (heightmap top + 1).
    pub(crate) fn get_height(&self, ty: HeightmapType, x: i32, z: i32) -> i32 {
        let cx = floor_div_i32(x, 16);
        let cz = floor_div_i32(z, 16);
        match self.chunks.get(&(cx, cz)) {
            Some(rc) => {
                rc.heightmaps
                    .get_first_available(ty, (x - cx * 16) as u16, (z - cz * 16) as u16)
            }
            None => self.min_y,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn any_height_matches(
        &self,
        ty: HeightmapType,
        min_x: i32,
        min_z: i32,
        max_x: i32,
        max_z: i32,
        required_min_y: i32,
        required_max_y: i32,
    ) -> bool {
        let min_cx = floor_div_i32(min_x, 16);
        let max_cx = floor_div_i32(max_x, 16);
        let min_cz = floor_div_i32(min_z, 16);
        let max_cz = floor_div_i32(max_z, 16);
        for cz in min_cz..=max_cz {
            let z_from = min_z.max(cz * 16);
            let z_to = max_z.min(cz * 16 + 15);
            for cx in min_cx..=max_cx {
                let rc = match self.chunks.get(&(cx, cz)) {
                    Some(rc) => rc,
                    None => {
                        // Empty proto-chunk heightmap has first available = min_y.
                        if self.min_y >= required_min_y && self.min_y <= required_max_y {
                            let x_from = min_x.max(cx * 16);
                            let x_to = max_x.min(cx * 16 + 15);
                            if x_from <= x_to && z_from <= z_to {
                                return true;
                            }
                        }
                        continue;
                    }
                };
                let x_from = min_x.max(cx * 16);
                let x_to = max_x.min(cx * 16 + 15);
                for x in x_from..=x_to {
                    for z in z_from..=z_to {
                        let height = rc.heightmaps.get_first_available(
                            ty,
                            (x - cx * 16) as u16,
                            (z - cz * 16) as u16,
                        );
                        if height >= required_min_y && height <= required_max_y {
                            return true;
                        }
                    }
                }
            }
        }
        false
    }

    pub(crate) fn get_biome(&self, x: i32, y: i32, z: i32) -> u16 {
        let cx = floor_div_i32(x, 16);
        let cz = floor_div_i32(z, 16);
        let clamped_y = clamp_i32(y, self.min_y, self.min_y + self.height - 1);
        match self.biomes.get(&(cx, cz)) {
            Some(b) => b.get_biome(x, clamped_y, z),
            None => 0,
        }
    }

    pub(crate) fn can_survive(&self, state: u16, x: i32, y: i32, z: i32) -> bool {
        let name = blocks::block_name(state);
        let below = self.get_block(x, y - 1, z);
        let below_name = blocks::block_name(below);
        let below_tag = |tag: &str| blocks::is_in_tag(below, tag);
        match name {
            "snow" => {
                if blocks::is_in_tag(below, "cannot_support_snow_layer") {
                    return false;
                }
                if blocks::is_in_tag(below, "support_override_snow_layer") {
                    return true;
                }
                blocks::has_full_collision_face(below, Direction::Up)
                    || (below_name == "snow" && blocks::property(below, "layers") == Some("8"))
            }
            "brown_mushroom" | "red_mushroom" => blocks::can_support_center(below, Direction::Up),
            "crimson_roots" => blocks::is_in_tag(below, "supports_crimson_roots"),
            "warped_roots" => blocks::is_in_tag(below, "supports_warped_roots"),
            "crimson_fungus" => blocks::is_in_tag(below, "supports_crimson_fungus"),
            "warped_fungus" => blocks::is_in_tag(below, "supports_warped_fungus"),
            "nether_sprouts" => blocks::is_in_tag(below, "supports_nether_sprouts"),
            "cactus" => {
                for d in Direction::HORIZONTAL {
                    let n = self.get_block(x + d.step_x(), y, z + d.step_z());
                    if blocks::is_solid(n) || blocks::is_in_tag(n, "lava") {
                        return false;
                    }
                    if blocks::is_lava_at(n) {
                        return false;
                    }
                }
                (below_name == "cactus" || blocks::is_in_tag(below, "supports_cactus"))
                    && !blocks::is_liquid(self.get_block(x, y + 1, z))
            }
            "sugar_cane" | "bamboo_sapling" | "bamboo" => {
                if name == "sugar_cane" {
                    if below_name == "sugar_cane" {
                        return true;
                    }
                    if blocks::is_in_tag(below, "supports_sugar_cane") {
                        for d in Direction::HORIZONTAL {
                            let nx = x + d.step_x();
                            let nz = z + d.step_z();
                            let ns = self.get_block(nx, y - 1, nz);
                            let nf = self.get_fluid(nx, y - 1, nz);
                            if (nf.is_water())
                                || blocks::is_in_tag(ns, "supports_sugar_cane_adjacently")
                            {
                                return true;
                            }
                        }
                    }
                    return false;
                }
                blocks::is_in_tag(below, "supports_bamboo") || below_name == "bamboo"
            }
            "lily_pad" => {
                let below_fluid = self.get_fluid(x, y - 1, z);
                let above_fluid = self.get_fluid(x, y, z);
                (below_fluid.is_water() && below_fluid.is_source()
                    || blocks::is_in_tag(below, "supports_lily_pad"))
                    && above_fluid.is_empty()
            }
            "seagrass" => {
                blocks::is_face_sturdy(below, Direction::Up)
                    && !blocks::is_in_tag(below, "cannot_support_seagrass")
            }
            "tall_seagrass" => {
                let half = blocks::property(state, "half").unwrap_or("lower");
                if half == "upper" {
                    below_name == "tall_seagrass"
                        && blocks::property(below, "half") == Some("lower")
                } else {
                    blocks::is_face_sturdy(below, Direction::Up)
                        && !blocks::is_in_tag(below, "cannot_support_seagrass")
                        && {
                            let f = self.get_fluid(x, y, z);
                            f.is_water() && f.amount == 8
                        }
                }
            }
            "sea_pickle" => blocks::is_face_sturdy(below, Direction::Up) || blocks::is_solid(below),
            "moss_carpet" => !blocks::is_air(below),
            "pale_moss_carpet" => {
                if blocks::property(state, "bottom") == Some("false") {
                    below_name == "pale_moss_carpet"
                        && blocks::property(below, "bottom") == Some("true")
                } else {
                    !blocks::is_air(below)
                }
            }
            "leaf_litter" => blocks::is_face_sturdy(below, Direction::Up),
            "pink_petals" | "wildflowers" => blocks::is_in_tag(below, "supports_vegetation"),
            "short_dry_grass" | "tall_dry_grass" | "dead_bush" => {
                blocks::is_in_tag(below, "supports_dry_vegetation")
            }
            "spore_blossom" => {
                blocks::is_face_sturdy(self.get_block(x, y + 1, z), Direction::Down)
                    && !self.get_fluid(x, y, z).is_water()
            }
            "small_dripleaf" => {
                let half = blocks::property(state, "half").unwrap_or("lower");
                if half == "upper" {
                    below_name == "small_dripleaf"
                        && blocks::property(below, "half") == Some("lower")
                } else {
                    blocks::is_in_tag(below, "supports_small_dripleaf")
                        || (self.get_fluid(x, y, z).is_water()
                            && self.get_fluid(x, y, z).is_source()
                            && blocks::is_in_tag(below, "supports_vegetation"))
                }
            }
            "tall_grass" | "large_fern" | "sunflower" | "lilac" | "rose_bush" | "peony" => {
                let half = blocks::property(state, "half").unwrap_or("lower");
                if half == "upper" {
                    below_name == name && blocks::property(below, "half") == Some("lower")
                } else {
                    blocks::is_in_tag(below, "supports_vegetation")
                }
            }
            "azalea" | "flowering_azalea" => blocks::is_in_tag(below, "supports_azalea"),
            "mangrove_propagule" => {
                if blocks::property(state, "hanging") == Some("true") {
                    blocks::is_in_tag(
                        self.get_block(x, y + 1, z),
                        "supports_hanging_mangrove_propagule",
                    )
                } else {
                    below_tag("supports_mangrove_propagule")
                }
            }
            "hanging_roots" => blocks::is_face_sturdy(self.get_block(x, y + 1, z), Direction::Down),
            "ladder" => {
                let facing =
                    Direction::from_name(blocks::property(state, "facing").unwrap_or("north"));
                let support = self.get_block(
                    x - facing.step_x(),
                    y - facing.step_y(),
                    z - facing.step_z(),
                );
                blocks::is_face_sturdy(support, facing)
            }
            name if name.ends_with("wall_torch") => {
                let facing =
                    Direction::from_name(blocks::property(state, "facing").unwrap_or("north"));
                let support = self.get_block(
                    x - facing.step_x(),
                    y - facing.step_y(),
                    z - facing.step_z(),
                );
                blocks::is_face_sturdy(support, facing)
            }
            name if name.ends_with("torch") && name != "torchflower" => {
                blocks::can_support_center(self.get_block(x, y - 1, z), Direction::Up)
            }
            name if name.ends_with("_button") => {
                let face = blocks::property(state, "face").unwrap_or("wall");
                let facing =
                    Direction::from_name(blocks::property(state, "facing").unwrap_or("north"));
                match face {
                    "floor" => blocks::is_face_sturdy(self.get_block(x, y - 1, z), Direction::Up),
                    "ceiling" => {
                        blocks::is_face_sturdy(self.get_block(x, y + 1, z), Direction::Down)
                    }
                    _ => {
                        let support = self.get_block(
                            x - facing.step_x(),
                            y - facing.step_y(),
                            z - facing.step_z(),
                        );
                        blocks::is_face_sturdy(support, facing)
                    }
                }
            }
            "ice_crystal" => {
                let facing = blocks::property(state, "facing").unwrap_or("up");
                let d = Direction::from_name(facing);
                let support = self.get_block(x - d.step_x(), y - d.step_y(), z - d.step_z());
                blocks::is_face_sturdy(support, d)
            }
            _ => {
                if name.ends_with("_sapling")
                    || name.ends_with("_tulip")
                    || name == "dandelion"
                    || name == "poppy"
                    || name == "blue_orchid"
                    || name == "allium"
                    || name == "azure_bluet"
                    || name == "oxeye_daisy"
                    || name == "cornflower"
                    || name == "lily_of_the_valley"
                    || name == "wither_rose"
                    || name == "torchflower"
                    || name == "closed_eyeblossom"
                    || name == "open_eyeblossom"
                    || name == "red_shrub"
                    || name == "short_grass"
                    || name == "fern"
                    || name == "bush"
                    || name == "firefly_bush"
                    || name == "sweet_berry_bush"
                {
                    blocks::is_in_tag(below, "supports_vegetation")
                } else {
                    true
                }
            }
        }
    }
}

/// Builds the random source used by decoration for a chunk.
pub(crate) fn decoration_random(seed: i64, chunk_x: i32, chunk_z: i32) -> (WorldgenRandom, i64) {
    let mut random = WorldgenRandom::with_xoroshiro(0);
    let decoration_seed = random.set_decoration_seed(seed, chunk_x * 16, chunk_z * 16);
    (random, decoration_seed)
}
