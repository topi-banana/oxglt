//! Cave and canyon carvers matching Minecraft 26.4.1.

use crate::generated::carvers::{
    Anchor, CanyonShape, CarverConfig, FloatProvider, HeightProvider, IntProvider, CANYON, CAVE,
    CAVE_EXTRA,
};
use crate::math::{mth_cos, mth_sin, RandomSource, WorldgenRandom};

/// `VerticalAnchor.Context` for the overworld.
#[derive(Clone, Copy)]
pub struct AnchorContext {
    pub(crate) min_y: i32,
    pub(crate) height: i32,
    pub(crate) sea_level: i32,
}

#[allow(dead_code)]
impl AnchorContext {
    pub(crate) fn overworld() -> Self {
        Self {
            min_y: -64,
            height: 384,
            sea_level: 63,
        }
    }
    fn max_y(&self) -> i32 {
        self.min_y + self.height - 1
    }
}

fn resolve_anchor(anchor: Anchor, ctx: AnchorContext) -> i32 {
    match anchor.kind {
        0 => anchor.value,
        1 => ctx.min_y + anchor.value,
        2 => ctx.max_y() - anchor.value,
        _ => ctx.sea_level + anchor.value,
    }
}

fn mth_next_int(random: &mut dyn RandomSource, min: i32, max: i32) -> i32 {
    if min >= max {
        min
    } else {
        random.next_int_bound(max - min + 1) + min
    }
}

fn sample_height(
    provider: HeightProvider,
    random: &mut dyn RandomSource,
    ctx: AnchorContext,
) -> i32 {
    match provider {
        HeightProvider::Uniform { min, max } => {
            let min_y = resolve_anchor(min, ctx);
            let max_y = resolve_anchor(max, ctx);
            if min_y > max_y {
                min_y
            } else {
                mth_next_int(random, min_y, max_y)
            }
        }
        HeightProvider::VeryBiasedToBottom { min, max, inner } => {
            let min_y = resolve_anchor(min, ctx);
            let max_y = resolve_anchor(max, ctx);
            if max_y - min_y - inner < 0 {
                min_y
            } else {
                let upper = mth_next_int(random, min_y + inner, max_y);
                let biased = mth_next_int(random, min_y, upper - 1);
                mth_next_int(random, min_y, biased - 1 + inner)
            }
        }
        HeightProvider::BiasedToBottom { min, max, inner } => {
            let min_y = resolve_anchor(min, ctx);
            let max_y = resolve_anchor(max, ctx);
            if max_y - min_y - inner < 0 {
                min_y
            } else {
                let limit = random.next_int_bound(max_y - min_y - inner + 1);
                random.next_int_bound(limit + inner) + min_y
            }
        }
        HeightProvider::Trapezoid { min, max, plateau } => {
            let min_y = resolve_anchor(min, ctx);
            let max_y = resolve_anchor(max, ctx);
            if min_y > max_y {
                min_y
            } else {
                let range = max_y - min_y;
                if plateau >= range {
                    mth_next_int(random, min_y, max_y)
                } else {
                    let plateau_start = (range - plateau) / 2;
                    let plateau_end = range - plateau_start;
                    min_y
                        + mth_next_int(random, 0, plateau_end)
                        + mth_next_int(random, 0, plateau_start)
                }
            }
        }
        HeightProvider::Constant(anchor) => resolve_anchor(anchor, ctx),
    }
}

fn sample_float(provider: FloatProvider, random: &mut dyn RandomSource) -> f32 {
    match provider {
        FloatProvider::Constant(v) => v,
        FloatProvider::Uniform { min, max } => random.next_float() * (max - min) + min,
        FloatProvider::Trapezoid { min, max, plateau } => {
            let range = max - min;
            let plateau_start = (range - plateau) / 2.0;
            let plateau_end = range - plateau_start;
            min + random.next_float() * plateau_end + random.next_float() * plateau_start
        }
        FloatProvider::ClampedNormal {
            mean,
            deviation,
            min,
            max,
        } => crate::math::clamp_f32(mean + (next_gaussian(random) as f32) * deviation, min, max),
    }
}

fn next_gaussian(random: &mut dyn RandomSource) -> f64 {
    // Marsaglia polar method (matches MarsagliaPolarGaussian).
    loop {
        let x = 2.0 * random.next_double() - 1.0;
        let y = 2.0 * random.next_double() - 1.0;
        let r2 = x * x + y * y;
        if r2 < 1.0 && r2 != 0.0 {
            let multiplier = libm::sqrt(-2.0 * libm::log(r2) / r2);
            return x * multiplier;
        }
    }
}

fn sample_int(provider: IntProvider, random: &mut dyn RandomSource) -> i32 {
    match provider {
        IntProvider::Constant(v) => v,
        IntProvider::Uniform { min, max } => mth_next_int(random, min, max),
        IntProvider::VeryBiasedToBottom { min, max } => {
            let a = random.next_int_bound(max - min + 1);
            let b = random.next_int_bound(a + 1);
            let c = random.next_int_bound(b + 1);
            min + c
        }
        IntProvider::BiasedToBottom { min, max, inner } => {
            let limit = random.next_int_bound(max - min - inner + 1);
            random.next_int_bound(limit + inner) + min
        }
        IntProvider::Trapezoid { min, max, plateau } => {
            let range = max - min;
            if plateau == 0 && max == -min {
                random.next_int_bound(max + 1) - random.next_int_bound(max + 1)
            } else if plateau == range {
                mth_next_int(random, min, max)
            } else {
                let plateau_start = (range - plateau) / 2;
                let plateau_end = range - plateau_start;
                min + mth_next_int(random, 0, plateau_end) + mth_next_int(random, 0, plateau_start)
            }
        }
    }
}

/// `CarvingMask`.
#[derive(Clone)]
pub struct CarvingMask {
    min_y: i32,
    max_y: i32,
    height: i32,
    bits: alloc::vec::Vec<u64>,
}

impl CarvingMask {
    fn new(min_y: i32, max_y: i32) -> Self {
        let height = max_y - min_y + 1;
        let bit_count = (256 * height) as usize;
        Self {
            min_y,
            max_y,
            height,
            bits: alloc::vec![0u64; bit_count.div_ceil(64)],
        }
    }

    #[inline]
    fn index(&self, x: i32, y: i32, z: i32) -> i32 {
        y - self.min_y + ((z + (x << 4)) * self.height)
    }

    fn carve(&mut self, x: i32, y: i32, z: i32) {
        let idx = self.index(x, y, z);
        if idx >= 0 {
            let idx = idx as usize;
            self.bits[idx / 64] |= 1u64 << (idx % 64);
        }
    }

    pub(crate) fn is_carved(&self, x: i32, y: i32, z: i32) -> bool {
        if y < self.min_y || y > self.max_y {
            return false;
        }
        let idx = self.index(x, y, z);
        if idx < 0 {
            return false;
        }
        let idx = idx as usize;
        (self.bits[idx / 64] >> (idx % 64)) & 1 != 0
    }

    fn is_empty(&self) -> bool {
        self.bits.iter().all(|&b| b == 0)
    }
}

trait CarverOutput {
    fn carve(&mut self, x: i32, y: i32, z: i32);
    fn min_y(&self) -> i32;
    fn max_y(&self) -> i32;
}

impl CarverOutput for CarvingMask {
    fn carve(&mut self, x: i32, y: i32, z: i32) {
        CarvingMask::carve(self, x, y, z);
    }
    fn min_y(&self) -> i32 {
        self.min_y
    }
    fn max_y(&self) -> i32 {
        self.max_y
    }
}

#[allow(clippy::too_many_arguments)]
fn carve_ellipsoid(
    chunk_x: i32,
    chunk_z: i32,
    x: f64,
    y: f64,
    z: f64,
    horizontal_radius: f64,
    vertical_radius: f64,
    output: &mut dyn CarverOutput,
    skip: &dyn Fn(f64, f64, f64, i32) -> bool,
) {
    let center_x = (chunk_x * 16 + 8) as f64;
    let center_z = (chunk_z * 16 + 8) as f64;
    let max_delta = 16.0 + horizontal_radius * 2.0;
    if (x - center_x).abs() > max_delta || (z - center_z).abs() > max_delta {
        return;
    }
    let chunk_min_x = chunk_x * 16;
    let chunk_min_z = chunk_z * 16;
    let min_x_index = (libm::floor(x - horizontal_radius) as i32 - chunk_min_x - 1).max(0);
    let max_x_index = (libm::floor(x + horizontal_radius) as i32 - chunk_min_x).min(15);
    let min_y = (libm::floor(y - vertical_radius) as i32 - 1).max(output.min_y());
    let max_y = (libm::floor(y + vertical_radius) as i32 + 1).min(output.max_y());
    let min_z_index = (libm::floor(z - horizontal_radius) as i32 - chunk_min_z - 1).max(0);
    let max_z_index = (libm::floor(z + horizontal_radius) as i32 - chunk_min_z).min(15);
    for x_index in min_x_index..=max_x_index {
        let world_x = chunk_x * 16 + x_index;
        let xd = (world_x as f64 + 0.5 - x) / horizontal_radius;
        for z_index in min_z_index..=max_z_index {
            let world_z = chunk_z * 16 + z_index;
            let zd = (world_z as f64 + 0.5 - z) / horizontal_radius;
            if xd * xd + zd * zd >= 1.0 {
                continue;
            }
            let mut world_y = max_y;
            while world_y > min_y {
                let yd = (world_y as f64 - 0.5 - y) / vertical_radius;
                if !skip(xd, yd, zd, world_y) {
                    output.carve(x_index, world_y, z_index);
                }
                world_y -= 1;
            }
        }
    }
}

fn can_reach(
    chunk_x: i32,
    chunk_z: i32,
    x: f64,
    z: f64,
    current_step: i32,
    total_steps: i32,
    thickness: f32,
) -> bool {
    let x_mid = (chunk_x * 16 + 8) as f64;
    let z_mid = (chunk_z * 16 + 8) as f64;
    let xd = x - x_mid;
    let zd = z - z_mid;
    let remaining = (total_steps - current_step) as f64;
    let rr = (thickness + 2.0f32 + 16.0f32) as f64;
    xd * xd + zd * zd - remaining * remaining <= rr * rr
}

#[allow(dead_code)]
pub(crate) fn generate_carving_mask(
    world_seed: i64,
    chunk_x: i32,
    chunk_z: i32,
    ctx: AnchorContext,
) -> Option<CarvingMask> {
    generate_carving_mask_for(
        world_seed,
        chunk_x,
        chunk_z,
        ctx,
        -64,
        384,
        &[CAVE, CAVE_EXTRA, CANYON],
    )
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn generate_carving_mask_for(
    world_seed: i64,
    chunk_x: i32,
    chunk_z: i32,
    ctx: AnchorContext,
    chunk_min_y: i32,
    chunk_height: i32,
    carvers: &[CarverConfig],
) -> Option<CarvingMask> {
    let mask_min_y = ctx.min_y.max(chunk_min_y) + 1;
    let mask_max_y = ctx.max_y().min(chunk_min_y + chunk_height - 1) - 7;
    let mut mask = CarvingMask::new(mask_min_y, mask_max_y);
    let mut random = WorldgenRandom::new(crate::math::LegacyRandom::new(0));
    for dx in -8..=8 {
        for dz in -8..=8 {
            let source_x = chunk_x + dx;
            let source_z = chunk_z + dz;
            for (index, carver) in carvers.iter().enumerate() {
                random.set_large_feature_seed(
                    world_seed.wrapping_add(index as i64),
                    source_x,
                    source_z,
                );
                if is_start_chunk(*carver, &mut random) {
                    carve(
                        carver,
                        ctx,
                        &mut random,
                        chunk_x,
                        chunk_z,
                        source_x,
                        source_z,
                        &mut mask,
                    );
                }
            }
        }
    }
    if mask.is_empty() {
        None
    } else {
        Some(mask)
    }
}

fn is_start_chunk(cfg: CarverConfig, random: &mut dyn RandomSource) -> bool {
    let probability = match cfg {
        CarverConfig::Cave { probability, .. } => probability,
        CarverConfig::Canyon { probability, .. } => probability,
    };
    random.next_float() <= probability
}

#[allow(clippy::too_many_arguments)]
fn carve(
    cfg: &CarverConfig,
    ctx: AnchorContext,
    random: &mut dyn RandomSource,
    chunk_x: i32,
    chunk_z: i32,
    source_x: i32,
    source_z: i32,
    output: &mut CarvingMask,
) {
    match *cfg {
        CarverConfig::Cave {
            probability: _,
            y,
            count,
            thickness,
            weird_thickness_bias,
            room_vertical_radius_multiplier,
            horizontal_radius_multiplier,
            vertical_radius_multiplier,
            start_vertical_radius_multiplier,
            floor_level,
        } => {
            let max_distance = 112;
            let cave_count = sample_int(count, random);
            for _ in 0..cave_count {
                let x = (source_x * 16 + random.next_int_bound(16)) as f64;
                let y = sample_height(y, random, ctx) as f64;
                let z = (source_z * 16 + random.next_int_bound(16)) as f64;
                let hrm = sample_float(horizontal_radius_multiplier, random) as f64;
                let vrm = sample_float(vertical_radius_multiplier, random) as f64;
                let svrm = sample_float(start_vertical_radius_multiplier, random) as f64;
                let fl = sample_float(floor_level, random) as f64;
                let skip = move |xd: f64, yd: f64, zd: f64, _world_y: i32| {
                    yd <= fl || xd * xd + yd * yd + zd * zd >= 1.0
                };
                let mut tunnels = 1;
                if random.next_int_bound(4) == 0 {
                    let y_scale = sample_float(room_vertical_radius_multiplier, random) as f64;
                    let room_thickness = 1.0f32 + random.next_float() * 6.0f32;
                    let horizontal_radius = 1.5
                        + (mth_sin((core::f64::consts::FRAC_PI_2 as f32) as f64) * room_thickness)
                            as f64;
                    let vertical_radius = horizontal_radius * y_scale;
                    carve_ellipsoid(
                        chunk_x,
                        chunk_z,
                        x + 1.0,
                        y,
                        z,
                        horizontal_radius,
                        vertical_radius,
                        output,
                        &skip,
                    );
                    tunnels += random.next_int_bound(4);
                }
                for _ in 0..tunnels {
                    let horizontal_rotation = random.next_float() * 6.2831855f32;
                    let vertical_rotation = (random.next_float() - 0.5f32) / 4.0f32;
                    let tunnel_thickness = get_thickness(thickness, weird_thickness_bias, random);
                    let distance = max_distance - random.next_int_bound(max_distance / 4);
                    let tunnel_seed = random.next_long();
                    cave_create_tunnel(
                        chunk_x,
                        chunk_z,
                        tunnel_seed,
                        x,
                        y,
                        z,
                        hrm,
                        vrm,
                        tunnel_thickness,
                        horizontal_rotation,
                        vertical_rotation,
                        0,
                        distance,
                        svrm,
                        output,
                        &skip,
                    );
                }
            }
        }
        CarverConfig::Canyon {
            probability: _,
            y,
            vertical_rotation,
            shape,
        } => {
            let max_distance = 112;
            let x = (source_x * 16 + random.next_int_bound(16)) as f64;
            let y = sample_height(y, random, ctx) as f64;
            let z = (source_z * 16 + random.next_int_bound(16)) as f64;
            let horizontal_rotation = random.next_float() * 6.2831855f32;
            let vrot = sample_float(vertical_rotation, random);
            let y_scale = sample_float(shape.y_scale, random) as f64;
            let canyon_thickness = sample_float(shape.thickness, random);
            let distance =
                (max_distance as f32 * sample_float(shape.distance_factor, random)) as i32;
            let tunnel_seed = random.next_long();
            canyon_do_carve(
                ctx,
                chunk_x,
                chunk_z,
                tunnel_seed,
                x,
                y,
                z,
                canyon_thickness,
                horizontal_rotation,
                vrot,
                0,
                distance,
                y_scale,
                shape,
                output,
            );
        }
    }
}

fn get_thickness(provider: FloatProvider, weird_bias: bool, random: &mut dyn RandomSource) -> f32 {
    let mut thickness = sample_float(provider, random);
    if weird_bias && random.next_int_bound(10) == 0 {
        thickness *= random.next_float() * random.next_float() * 3.0f32 + 1.0f32;
    }
    thickness
}

#[allow(clippy::too_many_arguments)]
fn cave_create_tunnel(
    chunk_x: i32,
    chunk_z: i32,
    tunnel_seed: i64,
    mut x: f64,
    mut y: f64,
    mut z: f64,
    horizontal_radius_multiplier: f64,
    vertical_radius_multiplier: f64,
    thickness: f32,
    mut horizontal_rotation: f32,
    mut vertical_rotation: f32,
    step: i32,
    dist: i32,
    y_scale: f64,
    output: &mut CarvingMask,
    skip: &dyn Fn(f64, f64, f64, i32) -> bool,
) {
    let mut random = crate::math::LegacyRandom::new(tunnel_seed);
    let split_point = random.next_int_bound(dist / 2) + dist / 4;
    let steep = random.next_int_bound(6) == 0;
    let mut y_rota = 0.0f32;
    let mut x_rota = 0.0f32;
    let mut current_step = step;
    while current_step < dist {
        let sin_arg = (core::f32::consts::PI * current_step as f32 / dist as f32) as f64;
        let horizontal_radius = 1.5 + (mth_sin(sin_arg) * thickness) as f64;
        let vertical_radius = horizontal_radius * y_scale;
        let cos_x = mth_cos(vertical_rotation as f64);
        x += (mth_cos(horizontal_rotation as f64) * cos_x) as f64;
        y += mth_sin(vertical_rotation as f64) as f64;
        z += (mth_sin(horizontal_rotation as f64) * cos_x) as f64;
        vertical_rotation *= if steep { 0.92 } else { 0.7 };
        vertical_rotation += x_rota * 0.1;
        horizontal_rotation += y_rota * 0.1;
        x_rota *= 0.9;
        y_rota *= 0.75;
        x_rota += (random.next_float() - random.next_float()) * random.next_float() * 2.0;
        y_rota += (random.next_float() - random.next_float()) * random.next_float() * 4.0;
        if current_step == split_point && thickness > 1.0 {
            let seed1 = random.next_long();
            let thick1 = random.next_float() * 0.5 + 0.5;
            cave_create_tunnel(
                chunk_x,
                chunk_z,
                seed1,
                x,
                y,
                z,
                horizontal_radius_multiplier,
                vertical_radius_multiplier,
                thick1,
                horizontal_rotation - (core::f64::consts::FRAC_PI_2 as f32),
                vertical_rotation / 3.0,
                current_step,
                dist,
                1.0,
                output,
                skip,
            );
            let seed2 = random.next_long();
            let thick2 = random.next_float() * 0.5 + 0.5;
            cave_create_tunnel(
                chunk_x,
                chunk_z,
                seed2,
                x,
                y,
                z,
                horizontal_radius_multiplier,
                vertical_radius_multiplier,
                thick2,
                horizontal_rotation + (core::f64::consts::FRAC_PI_2 as f32),
                vertical_rotation / 3.0,
                current_step,
                dist,
                1.0,
                output,
                skip,
            );
            return;
        }
        if random.next_int_bound(4) != 0 {
            if !can_reach(chunk_x, chunk_z, x, z, current_step, dist, thickness) {
                return;
            }
            carve_ellipsoid(
                chunk_x,
                chunk_z,
                x,
                y,
                z,
                horizontal_radius * horizontal_radius_multiplier,
                vertical_radius * vertical_radius_multiplier,
                output,
                skip,
            );
        }
        current_step += 1;
    }
}

#[allow(clippy::too_many_arguments)]
fn canyon_do_carve(
    ctx: AnchorContext,
    chunk_x: i32,
    chunk_z: i32,
    tunnel_seed: i64,
    mut x: f64,
    mut y: f64,
    mut z: f64,
    thickness: f32,
    mut horizontal_rotation: f32,
    mut vertical_rotation: f32,
    step: i32,
    distance: i32,
    y_scale: f64,
    shape: CanyonShape,
    output: &mut CarvingMask,
) {
    let mut random = crate::math::LegacyRandom::new(tunnel_seed);
    let width_factor_per_height =
        canyon_init_width_factors(ctx, &mut random, shape.width_smoothness);
    let mut y_rota = 0.0f32;
    let mut x_rota = 0.0f32;
    let skip = |xd: f64, yd: f64, zd: f64, y1: i32| {
        let y_index = y1 - ctx.min_y;
        let idx = (y_index - 1) as usize;
        (xd * xd + zd * zd) * width_factor_per_height[idx] as f64 + yd * yd / 6.0 >= 1.0
    };
    let mut current_step = step;
    while current_step < distance {
        let sin_arg = (current_step as f32 * core::f32::consts::PI / distance as f32) as f64;
        let mut horizontal_radius = 1.5 + (mth_sin(sin_arg) * thickness) as f64;
        let mut vertical_radius = horizontal_radius * y_scale;
        horizontal_radius *= sample_float(shape.horizontal_radius_factor, &mut random) as f64;
        vertical_radius = canyon_update_vertical_radius(
            &mut random,
            vertical_radius,
            distance as f32,
            current_step as f32,
            shape,
        );
        let xc = mth_cos(vertical_rotation as f64);
        let xs = mth_sin(vertical_rotation as f64);
        x += (mth_cos(horizontal_rotation as f64) * xc) as f64;
        y += xs as f64;
        z += (mth_sin(horizontal_rotation as f64) * xc) as f64;
        vertical_rotation *= 0.7;
        vertical_rotation += x_rota * 0.05;
        horizontal_rotation += y_rota * 0.05;
        x_rota *= 0.8;
        y_rota *= 0.5;
        x_rota += (random.next_float() - random.next_float()) * random.next_float() * 2.0;
        y_rota += (random.next_float() - random.next_float()) * random.next_float() * 4.0;
        if random.next_int_bound(4) != 0 {
            if !can_reach(chunk_x, chunk_z, x, z, current_step, distance, thickness) {
                return;
            }
            carve_ellipsoid(
                chunk_x,
                chunk_z,
                x,
                y,
                z,
                horizontal_radius,
                vertical_radius,
                output,
                &skip,
            );
        }
        current_step += 1;
    }
}

fn canyon_init_width_factors(
    ctx: AnchorContext,
    random: &mut dyn RandomSource,
    width_smoothness: i32,
) -> alloc::vec::Vec<f32> {
    let depth = ctx.height as usize;
    let mut factors = alloc::vec![0.0f32; depth];
    let mut width_factor = 1.0f32;
    for (y_index, slot) in factors.iter_mut().enumerate() {
        if y_index == 0 || random.next_int_bound(width_smoothness) == 0 {
            width_factor = 1.0f32 + random.next_float() * random.next_float();
        }
        *slot = width_factor * width_factor;
    }
    factors
}

fn canyon_update_vertical_radius(
    random: &mut dyn RandomSource,
    vertical_radius: f64,
    distance: f32,
    current_step: f32,
    shape: CanyonShape,
) -> f64 {
    let vertical_multiplier = 1.0f32 - libm::fabsf(0.5f32 - current_step / distance) * 2.0f32;
    let factor = shape.vertical_radius_default_factor
        + shape.vertical_radius_center_factor * vertical_multiplier;
    factor as f64 * vertical_radius * (random.next_float() * (1.0f32 - 0.75f32) + 0.75f32) as f64
}
