//! Evaluator for Minecraft 26.4.1 density functions, including the volume
//! sampling semantics of the compiled samplers.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::rc::Rc;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::generated::density::{roots, Expr, GradientCoordinate, SplinePoint, EXPRS};
use crate::generated::noise::NOISES;
use crate::math::{
    clamp_f32, floor_div_i32, floor_mod_i32, java_max_f32, java_min_f32, lerp_f32, mth_floor_f32,
    sqrt_f32, square_f32, LegacyRandom, PositionalRandomFactory, RandomSource,
};
use crate::noise::{BlendedNoiseSampler, CubeNoiseConfig, NormalNoise, SimplexNoise};

/// A `DensityVolume` (same field semantics as vanilla).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Volume {
    pub(crate) size_x: i32,
    pub(crate) size_y: i32,
    pub(crate) size_z: i32,
    pub(crate) min_x: i32,
    pub(crate) min_y: i32,
    pub(crate) min_z: i32,
    step_x: i32,
    step_y: i32,
    step_z: i32,
}

impl Volume {
    pub(crate) fn new(
        size_x: i32,
        size_y: i32,
        size_z: i32,
        min_x: i32,
        min_y: i32,
        min_z: i32,
    ) -> Self {
        Self {
            size_x,
            size_y,
            size_z,
            min_x,
            min_y,
            min_z,
            step_x: 1,
            step_y: 1,
            step_z: 1,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn with_steps(
        size_x: i32,
        size_y: i32,
        size_z: i32,
        min_x: i32,
        min_y: i32,
        min_z: i32,
        step_x: i32,
        step_y: i32,
        step_z: i32,
    ) -> Self {
        Self {
            size_x,
            size_y,
            size_z,
            min_x,
            min_y,
            min_z,
            step_x,
            step_y,
            step_z,
        }
    }

    #[inline]
    pub(crate) fn size(&self) -> usize {
        (self.size_x * self.size_y * self.size_z) as usize
    }

    #[inline]
    pub(crate) fn index(&self, x: i32, y: i32, z: i32) -> usize {
        (y + (z + x * self.size_z) * self.size_y) as usize
    }

    #[inline]
    pub(crate) fn block_x(&self, x: i32) -> i32 {
        self.min_x + x * self.step_x
    }

    #[inline]
    pub(crate) fn block_y(&self, y: i32) -> i32 {
        self.min_y + y * self.step_y
    }

    #[inline]
    pub(crate) fn block_z(&self, z: i32) -> i32 {
        self.min_z + z * self.step_z
    }

    #[inline]
    pub(crate) fn max_block_x(&self) -> i32 {
        self.block_x(self.size_x - 1)
    }
    #[inline]
    pub(crate) fn max_block_y(&self) -> i32 {
        self.block_y(self.size_y - 1)
    }
    #[inline]
    pub(crate) fn max_block_z(&self) -> i32 {
        self.block_z(self.size_z - 1)
    }

    #[inline]
    fn stride_x(&self) -> i32 {
        self.size_z * self.size_y
    }
    #[inline]
    fn stride_z(&self) -> i32 {
        self.size_y
    }
}

#[inline]
fn f64_to_f32(v: f64) -> f32 {
    v as f32
}

#[allow(dead_code)]
pub struct DensityWorld {
    pub(crate) noises: Vec<NormalNoise>,
    blended: Vec<Option<BlendedNoiseSampler>>,
    pub(crate) min_y: i32,
    pub(crate) height: i32,
    pub(crate) sea_level: i32,
    seed: i64,
    use_legacy_random: bool,
    end_island_noise: SimplexNoise,
    beardifier: RefCell<Option<Rc<crate::structure::beardifier::Beardifier>>>,
}

impl DensityWorld {
    /// Overworld density world (kept as the default convenience constructor).
    pub(crate) fn new(random_factory: &PositionalRandomFactory, seed: i64) -> Self {
        Self::new_with_settings(random_factory, seed, false, -64, 384, 63)
    }

    pub(crate) fn new_with_settings(
        random_factory: &PositionalRandomFactory,
        seed: i64,
        use_legacy_random: bool,
        min_y: i32,
        height: i32,
        sea_level: i32,
    ) -> Self {
        let mut noises = Vec::with_capacity(NOISES.len());
        for def in NOISES {
            let noise = if def.name == "nether/temperature" {
                let mut random = LegacyRandom::new(seed);
                NormalNoise::create_legacy_nether(def, &mut random)
            } else if def.name == "nether/vegetation" {
                let mut random = LegacyRandom::new(seed.wrapping_add(1));
                NormalNoise::create_legacy_nether(def, &mut random)
            } else {
                let identifier = alloc::format!("minecraft:{}", def.name);
                let mut random = random_factory.from_hash_of(&identifier);
                NormalNoise::create(def, &mut random)
            };
            noises.push(noise);
        }
        let mut blended = Vec::with_capacity(EXPRS.len());
        for expr in EXPRS {
            match expr {
                Expr::OldBlendedNoise {
                    xz_scale,
                    y_scale,
                    xz_factor,
                    y_factor,
                    smear_scale_multiplier,
                } => {
                    let cube = CubeNoiseConfig {
                        xz_scale: *xz_scale,
                        y_scale: *y_scale,
                        xz_factor: *xz_factor,
                        y_factor: *y_factor,
                        smear_scale_multiplier: *smear_scale_multiplier,
                    };
                    let sampler = if use_legacy_random {
                        let mut random = LegacyRandom::new(seed);
                        BlendedNoiseSampler::new(&cube, &mut random)
                    } else {
                        let mut random = random_factory.from_hash_of("minecraft:terrain");
                        BlendedNoiseSampler::new(&cube, &mut random)
                    };
                    blended.push(Some(sampler));
                }
                _ => blended.push(None),
            }
        }
        let mut island_random = LegacyRandom::new(seed);
        island_random.consume_count(17292);
        let end_island_noise = SimplexNoise::new(&mut island_random, true);
        Self {
            noises,
            blended,
            min_y,
            height,
            sea_level,
            seed,
            use_legacy_random,
            end_island_noise,
            beardifier: RefCell::new(None),
        }
    }

    pub(crate) fn set_beardifier(
        &self,
        beard: Option<Rc<crate::structure::beardifier::Beardifier>>,
    ) {
        *self.beardifier.borrow_mut() = beard;
    }

    #[inline]
    fn anchor_y(&self, kind: u8, value: i32) -> i32 {
        match kind {
            0 => value,
            1 => self.min_y + value,
            2 => (self.min_y + self.height - 1) - value,
            3 => self.sea_level + value,
            _ => value,
        }
    }

    #[inline]
    fn gradient_coordinate(&self, coord: GradientCoordinate) -> i32 {
        self.anchor_y(coord.kind, coord.value)
    }

    fn find_surface_from(
        &self,
        density_idx: u32,
        x: i32,
        z: i32,
        upper_bound: f32,
        lower_bound: i32,
        cell_height: i32,
    ) -> i32 {
        let top_y = mth_floor_f32(upper_bound / cell_height as f32) * cell_height;
        if top_y <= lower_bound {
            return lower_bound;
        }
        let mut probe_y = top_y;
        while probe_y >= lower_bound {
            if self.eval_get(density_idx, x, probe_y, z) > 0.0 {
                return probe_y;
            }
            probe_y -= cell_height;
        }
        lower_bound
    }

    fn end_island_height_value(&self, section_x: i32, section_z: i32) -> f32 {
        let chunk_x = section_x / 2;
        let chunk_z = section_z / 2;
        let sub_section_x = section_x % 2;
        let sub_section_z = section_z % 2;
        let mut doffs = -100.0f32;
        for xo in -12i32..=12 {
            for zo in -12i32..=12 {
                let total_x = (chunk_x + xo) as i64;
                let total_z = (chunk_z + zo) as i64;
                if total_x
                    .wrapping_mul(total_x)
                    .wrapping_add(total_z.wrapping_mul(total_z))
                    > 4096
                    && self.end_island_noise.get_2d(total_x as f64, total_z as f64) < -0.9f32
                {
                    let island_size = (((total_x as f32).abs() * 3439.0f32
                        + (total_z as f32).abs() * 147.0f32)
                        % 13.0f32)
                        + 9.0f32;
                    let xd = (sub_section_x - xo * 2) as f32;
                    let zd = (sub_section_z - zo * 2) as f32;
                    let new_doffs = 100.0f32 - sqrt_f32(xd * xd + zd * zd) * island_size;
                    let new_doffs = clamp_f32(new_doffs, -100.0f32, 80.0f32);
                    doffs = java_max_f32(doffs, new_doffs);
                }
            }
        }
        doffs
    }

    fn end_outer_islands_value(&self, block_x: i32, block_z: i32) -> f32 {
        let section_x = block_x / 8;
        let section_z = block_z / 8;
        (self.end_island_height_value(section_x, section_z) - 8.0f32) / 128.0f32
    }

    fn distance_to_point_value(
        x: i32,
        y: i32,
        z: i32,
        px: i32,
        py: i32,
        pz: i32,
        metric: u8,
    ) -> f32 {
        let dx = px.wrapping_sub(x) as f32;
        let dy = py.wrapping_sub(y) as f32;
        let dz = pz.wrapping_sub(z) as f32;
        match metric {
            0 => sqrt_f32(dx * dx + dy * dy + dz * dz),
            1 => dx * dx + dy * dy + dz * dz,
            2 => dx.abs() + dy.abs() + dz.abs(),
            _ => java_max_f32(java_max_f32(dx.abs(), dy.abs()), dz.abs()),
        }
    }

    /// `DensitySampler.sampleValue` (uncached point evaluation).
    pub(crate) fn eval_get(&self, idx: u32, x: i32, y: i32, z: i32) -> f32 {
        match &EXPRS[idx as usize] {
            Expr::Const(v) => *v,
            Expr::Noise {
                noise,
                xz_scale,
                y_scale,
            } => self.noises[*noise as usize].get(
                x as f64 * *xz_scale,
                y as f64 * *y_scale,
                z as f64 * *xz_scale,
            ),
            Expr::NoiseXz {
                noise,
                xz_scale,
                y_scale,
                shift_x,
                shift_z,
            } => {
                let sx = self.eval_get(*shift_x, x, y, z);
                let sz = self.eval_get(*shift_z, x, y, z);
                self.noises[*noise as usize].get(
                    x as f64 * *xz_scale + sx as f64,
                    y as f64 * *y_scale,
                    z as f64 * *xz_scale + sz as f64,
                )
            }
            Expr::NoiseXyz {
                noise,
                xz_scale,
                y_scale,
                shift_x,
                shift_y,
                shift_z,
            } => {
                let sx = self.eval_get(*shift_x, x, y, z);
                let sy = self.eval_get(*shift_y, x, y, z);
                let sz = self.eval_get(*shift_z, x, y, z);
                self.noises[*noise as usize].get(
                    x as f64 * *xz_scale + sx as f64,
                    y as f64 * *y_scale + sy as f64,
                    z as f64 * *xz_scale + sz as f64,
                )
            }
            Expr::OldBlendedNoise { .. } => {
                self.blended[idx as usize].as_ref().unwrap().get(x, y, z)
            }
            Expr::DistanceToPoint {
                x: px,
                y: py,
                z: pz,
                metric,
            } => Self::distance_to_point_value(x, y, z, *px, *py, *pz, *metric),
            Expr::EndOuterIslands => self.end_outer_islands_value(x, z),
            Expr::Abs(i) => self.eval_get(*i, x, y, z).abs(),
            Expr::Square(i) => square_f32(self.eval_get(*i, x, y, z)),
            Expr::Cube(i) => {
                let v = self.eval_get(*i, x, y, z);
                v * v * v
            }
            Expr::Sqrt(i) => sqrt_f32(self.eval_get(*i, x, y, z)),
            Expr::HalfNegative(i) => {
                let v = self.eval_get(*i, x, y, z);
                if v > 0.0 {
                    v
                } else {
                    v * 0.5
                }
            }
            Expr::QuarterNegative(i) => {
                let v = self.eval_get(*i, x, y, z);
                if v > 0.0 {
                    v
                } else {
                    v * 0.25
                }
            }
            Expr::Reciprocal(i) => 1.0 / self.eval_get(*i, x, y, z),
            Expr::Negate(i) => -self.eval_get(*i, x, y, z),
            Expr::Squeeze(i) => {
                let v = clamp_f32(self.eval_get(*i, x, y, z), -1.0, 1.0);
                v / 2.0 - (v * v * v) / 24.0
            }
            Expr::Log(i) => f64_to_f32(libm::log(self.eval_get(*i, x, y, z) as f64)),
            Expr::Sign(i) => {
                let v = self.eval_get(*i, x, y, z);
                if v == 0.0 {
                    0.0
                } else if v.is_nan() {
                    f32::NAN
                } else if v > 0.0 {
                    1.0
                } else {
                    -1.0
                }
            }
            Expr::Add(a, b) => self.eval_get(*a, x, y, z) + self.eval_get(*b, x, y, z),
            Expr::Sub(a, b) => self.eval_get(*a, x, y, z) - self.eval_get(*b, x, y, z),
            Expr::Mul(a, b) => {
                let left = self.eval_get(*a, x, y, z);
                if left == 0.0 {
                    0.0
                } else {
                    left * self.eval_get(*b, x, y, z)
                }
            }
            Expr::Div(a, b) => {
                let left = self.eval_get(*a, x, y, z);
                if left == 0.0 {
                    0.0
                } else {
                    left / self.eval_get(*b, x, y, z)
                }
            }
            Expr::Min(a, b) => {
                let l = self.eval_get(*a, x, y, z);
                java_min_f32(l, self.eval_get(*b, x, y, z))
            }
            Expr::Max(a, b) => {
                let l = self.eval_get(*a, x, y, z);
                java_max_f32(l, self.eval_get(*b, x, y, z))
            }
            Expr::Pow(a, b) => {
                let base = self.eval_get(*a, x, y, z);
                let exp = self.eval_get(*b, x, y, z);
                f64_to_f32(libm::pow(base as f64, exp as f64))
            }
            Expr::Clamp(i, min, max) => clamp_f32(self.eval_get(*i, x, y, z), *min, *max),
            Expr::Lerp(alpha, first, second) => {
                let a = self.eval_get(*alpha, x, y, z);
                if a == 0.0 {
                    self.eval_get(*first, x, y, z)
                } else if a == 1.0 {
                    self.eval_get(*second, x, y, z)
                } else {
                    let f = self.eval_get(*first, x, y, z);
                    let s = self.eval_get(*second, x, y, z);
                    lerp_f32(a, f, s)
                }
            }
            Expr::RangeChoice {
                input,
                min,
                max,
                when_in_range,
                when_out_of_range,
            } => {
                let v = self.eval_get(*input, x, y, z);
                if v >= *min && v < *max {
                    self.eval_get(*when_in_range, x, y, z)
                } else {
                    self.eval_get(*when_out_of_range, x, y, z)
                }
            }
            Expr::IntervalSelect {
                input,
                thresholds,
                functions,
            } => {
                let v = self.eval_get(*input, x, y, z);
                let mut selected = functions.len() - 1;
                for (i, t) in thresholds.iter().enumerate() {
                    if v < *t {
                        selected = i;
                        break;
                    }
                }
                self.eval_get(functions[selected], x, y, z)
            }
            Expr::Spline { coordinate, points } => {
                self.eval_spline_get(*coordinate, points, x, y, z)
            }
            Expr::Gradient {
                axis,
                tiling,
                from,
                to,
                from_value,
                to_value,
            } => {
                let from_coord = self.gradient_coordinate(*from);
                let mut to_coord = self.gradient_coordinate(*to);
                if from_coord == to_coord {
                    to_coord = from_coord + 1;
                }
                let coordinate_range = to_coord - from_coord;
                let coordinate_factor = (*to_value - *from_value) / coordinate_range as f32;
                let coord = match *axis {
                    0 => x,
                    1 => y,
                    _ => z,
                };

                match tiling {
                    0 => {
                        let min_c = from_coord.min(to_coord);
                        let max_c = from_coord.max(to_coord);
                        let rel = clamp_int(coord, min_c, max_c).wrapping_sub(from_coord);
                        *from_value + rel as f32 * coordinate_factor
                    }
                    1 => {
                        let rel = coord.wrapping_sub(from_coord);
                        *from_value
                            + floor_mod_i32(rel, coordinate_range) as f32 * coordinate_factor
                    }
                    _ => {
                        let rel = coord.wrapping_sub(from_coord);
                        let tile = floor_div_i32(rel, coordinate_range);
                        let local = rel.wrapping_sub(tile.wrapping_mul(coordinate_range));
                        if tile & 1 == 0 {
                            *from_value + local as f32 * coordinate_factor
                        } else {
                            *from_value + (coordinate_range - local) as f32 * coordinate_factor
                        }
                    }
                }
            }
            Expr::Upscale {
                input,
                mode_x,
                cell_x,
                mode_y,
                cell_y,
                mode_z,
                cell_z,
            } => self.upscale_eval_get(
                *input, *mode_x, *cell_x, *mode_y, *cell_y, *mode_z, *cell_z, x, y, z,
            ),
            Expr::BlendDensity(i) => self.eval_get(*i, x, y, z),
            Expr::FindTopSurface {
                density,
                upper_bound,
                lower_bound,
                cell_height,
            } => {
                // Compiled through SliceFunction.YSampler(0)
                let upper = self.eval_get(*upper_bound, x, 0, z);
                self.find_surface_from(*density, x, z, upper, *lower_bound, *cell_height) as f32
            }
            Expr::Cache(i) => self.eval_get(*i, x, y, z),
            Expr::ShiftA { noise } => {
                self.noises[*noise as usize].get(x as f64 * 0.25, 0.0, z as f64 * 0.25) * 4.0
            }
            Expr::ShiftB { noise } => {
                self.noises[*noise as usize].get(z as f64 * 0.25, x as f64 * 0.25, 0.0) * 4.0
            }
            Expr::Shift { noise } => {
                self.noises[*noise as usize].get(x as f64 * 0.25, y as f64 * 0.25, z as f64 * 0.25)
                    * 4.0
            }
            Expr::BlendAlpha => 1.0,
            Expr::BlendOffset => 0.0,
            Expr::Beardifier => {
                let beard = self.beardifier.borrow();
                beard
                    .as_ref()
                    .map(|b| b.sample_value(x, y, z))
                    .unwrap_or(0.0)
            }
            Expr::Slice {
                axis,
                coordinate,
                input,
            } => {
                let (x, y, z) = match *axis {
                    0 => (*coordinate, y, z),
                    1 => (x, *coordinate, z),
                    _ => (x, y, *coordinate),
                };
                self.eval_get(*input, x, y, z)
            }
            Expr::DomainWarp {
                input,
                offset_x,
                offset_y,
                offset_z,
            } => {
                let ox = self.eval_get(*offset_x, x, y, z) as i32;
                let oy = self.eval_get(*offset_y, x, y, z) as i32;
                let oz = self.eval_get(*offset_z, x, y, z) as i32;
                self.eval_get(*input, x + ox, y + oy, z + oz)
            }
        }
    }

    fn eval_spline_get(
        &self,
        coordinate: u32,
        points: &[SplinePoint],
        x: i32,
        y: i32,
        z: i32,
    ) -> f32 {
        let input = self.eval_get(coordinate, x, y, z);
        self.cubic_spline_sample(points, input, &|idx| self.eval_get(idx, x, y, z))
    }

    #[allow(clippy::too_many_arguments)]
    fn eval_spline_from_values(
        &self,
        coordinate: u32,
        points: &[SplinePoint],
        point_index: usize,
        coord_values: &[(u32, Vec<f32>)],
    ) -> f32 {
        let input = coord_values
            .iter()
            .find(|(c, _)| *c == coordinate)
            .map(|(_, vals)| vals[point_index])
            .unwrap_or(0.0);
        self.cubic_spline_sample(points, input, &|idx| {
            self.eval_spline_value_at_index(idx, point_index, coord_values)
        })
    }

    fn eval_spline_value_at_index(
        &self,
        idx: u32,
        point_index: usize,
        coord_values: &[(u32, Vec<f32>)],
    ) -> f32 {
        match &EXPRS[idx as usize] {
            Expr::Const(v) => *v,
            Expr::Spline { coordinate, points } => {
                self.eval_spline_from_values(*coordinate, points, point_index, coord_values)
            }
            _ => 0.0,
        }
    }

    fn cubic_spline_sample(
        &self,
        points: &[SplinePoint],
        input: f32,
        sample_value: &dyn Fn(u32) -> f32,
    ) -> f32 {
        let linear_extend = |value: f32, derivative: f32, location: f32| -> f32 {
            if derivative == 0.0 {
                value
            } else {
                value + derivative * (input - location)
            }
        };
        if input.is_nan() {
            return f32::NAN;
        }
        let last_index = points.len() - 1;
        if input <= points[0].location {
            let v = self.spline_point_value(points[0].value, sample_value);
            return linear_extend(v, points[0].derivative, points[0].location);
        }
        if input >= points[last_index].location {
            let v = self.spline_point_value(points[last_index].value, sample_value);
            return linear_extend(
                v,
                points[last_index].derivative,
                points[last_index].location,
            );
        }
        let mut i2 = 1usize;
        while i2 < last_index && input >= points[i2].location {
            i2 += 1;
        }
        let i1 = i2 - 1;
        let x1 = points[i1].location;
        let x2 = points[i2].location;
        let y1 = self.spline_point_value(points[i1].value, sample_value);
        let y2 = self.spline_point_value(points[i2].value, sample_value);
        let dx = x2 - x1;
        let dy = y2 - y1;
        let t = (input - x1) / dx;
        let a = points[i1].derivative * dx - dy;
        let b = -points[i2].derivative * dx + dy;
        let base = lerp_f32(t, y1, y2);
        let curve = t * (1.0 - t) * lerp_f32(t, a, b);
        base + curve
    }

    fn spline_point_value(&self, idx: u32, sample_value: &dyn Fn(u32) -> f32) -> f32 {
        match &EXPRS[idx as usize] {
            Expr::Const(v) => *v,
            Expr::Spline { .. } => sample_value(idx),
            _ => 0.0,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn upscale_eval_get(
        &self,
        input: u32,
        mode_x: u8,
        cell_x: u8,
        mode_y: u8,
        cell_y: u8,
        mode_z: u8,
        cell_z: u8,
        x: i32,
        y: i32,
        z: i32,
    ) -> f32 {
        let x_in = floor_mod_i32(x, cell_x as i32);
        let y_in = floor_mod_i32(y, cell_y as i32);
        let z_in = floor_mod_i32(z, cell_z as i32);
        if x_in == 0
            && mode_exact_on_vertex(mode_x)
            && y_in == 0
            && mode_exact_on_vertex(mode_y)
            && z_in == 0
            && mode_exact_on_vertex(mode_z)
        {
            return self.eval_get(input, x, y, z);
        }
        let sx_count = mode_sample_count(mode_x);
        let sy_count = mode_sample_count(mode_y);
        let sz_count = mode_sample_count(mode_z);
        let vol = Volume::with_steps(
            sx_count,
            sy_count,
            sz_count,
            x - x_in - mode_samples_before(mode_x) * cell_x as i32,
            y - y_in - mode_samples_before(mode_y) * cell_y as i32,
            z - z_in - mode_samples_before(mode_z) * cell_z as i32,
            cell_x as i32,
            cell_y as i32,
            cell_z as i32,
        );
        let buf = self.sample_volume(input, &vol);
        // linear-only fast path matching PolymorphicUpscaler.upscaleValue
        let c_x = linear_coeff(x_in, cell_x as i32, mode_x);
        let c_y = linear_coeff(y_in, cell_y as i32, mode_y);
        let c_z = linear_coeff(z_in, cell_z as i32, mode_z);
        if sx_count == 2
            && sy_count == 2
            && sz_count == 2
            && mode_x == 1
            && mode_y == 1
            && mode_z == 1
        {
            let mut scratch_x = [0.0f32; 4];
            for i in 0..4 {
                scratch_x[i] = c_x.0 * buf[i] + c_x.1 * buf[i + 4];
            }
            let mut scratch_z = [0.0f32; 2];
            for i in 0..2 {
                scratch_z[i] = c_z.0 * scratch_x[i] + c_z.1 * scratch_x[i + 2];
            }
            c_y.0 * scratch_z[0] + c_y.1 * scratch_z[1]
        } else if sx_count == 1 && sy_count == 1 && sz_count == 1 {
            buf[0]
        } else {
            // keep exact linear fallback for other linear counts (not used by 26.4 overworld)
            let mut value = 0.0f32;
            let stride_x = (sz_count * sy_count) as usize;
            let stride_z = sy_count as usize;
            let sz_count_usize = sz_count as usize;
            let sy_count_usize = sy_count as usize;
            for (idx, v) in buf.iter().enumerate() {
                let ox = idx / stride_x;
                let oz = (idx / stride_z) % sz_count_usize;
                let oy = idx % sy_count_usize;
                let cx = linear_coeff(x_in + ox as i32, cell_x as i32, mode_x);
                let cy = linear_coeff(y_in + oy as i32, cell_y as i32, mode_y);
                let cz = linear_coeff(z_in + oz as i32, cell_z as i32, mode_z);
                value += cx.0 * cy.0 * cz.0 * *v;
            }
            value
        }
    }

    /// `DensitySampler.sampleVolume`.
    pub(crate) fn sample_volume(&self, idx: u32, vol: &Volume) -> Vec<f32> {
        let mut cache = BTreeMap::new();
        self.sample_volume_cached(idx, vol, &mut cache)
    }

    fn sample_volume_cached(
        &self,
        idx: u32,
        vol: &Volume,
        cache: &mut BTreeMap<(u32, Volume), Vec<f32>>,
    ) -> Vec<f32> {
        let size = vol.size();
        if let Expr::Cache(i) = &EXPRS[idx as usize] {
            let key = (*i, *vol);
            if let Some(v) = cache.get(&key) {
                return v.clone();
            }
            let out = self.sample_volume_cached(*i, vol, cache);
            cache.insert(key, out.clone());
            return out;
        }
        match &EXPRS[idx as usize] {
            Expr::Const(v) => vec![*v; size],
            Expr::Noise {
                noise,
                xz_scale,
                y_scale,
            } => {
                let mut out = vec![0.0f32; size];
                let n = &self.noises[*noise as usize];
                for x in 0..vol.size_x {
                    let bx = vol.block_x(x);
                    for z in 0..vol.size_z {
                        let bz = vol.block_z(z);
                        for y in 0..vol.size_y {
                            let by = vol.block_y(y);
                            out[vol.index(x, y, z)] =
                                n.add_to_volume_point(bx, by, bz, *xz_scale, *y_scale, 1.0);
                        }
                    }
                }
                out
            }
            Expr::NoiseXz {
                noise,
                xz_scale,
                y_scale,
                shift_x,
                shift_z,
            } => {
                let sx = self.sample_volume_cached(*shift_x, vol, cache);
                let sz = self.sample_volume_cached(*shift_z, vol, cache);
                let mut out = vec![0.0f32; size];
                let n = &self.noises[*noise as usize];
                for x in 0..vol.size_x {
                    let base_x = vol.block_x(x) as f64 * *xz_scale;
                    for z in 0..vol.size_z {
                        let base_z = vol.block_z(z) as f64 * *xz_scale;
                        for y in 0..vol.size_y {
                            let i = vol.index(x, y, z);
                            let noise_x = base_x + sx[i] as f64;
                            let noise_y = vol.block_y(y) as f64 * *y_scale;
                            let noise_z = base_z + sz[i] as f64;
                            out[i] = n.get(noise_x, noise_y, noise_z);
                        }
                    }
                }
                out
            }
            Expr::NoiseXyz {
                noise,
                xz_scale,
                y_scale,
                shift_x,
                shift_y,
                shift_z,
            } => {
                let sx = self.sample_volume_cached(*shift_x, vol, cache);
                let sy = self.sample_volume_cached(*shift_y, vol, cache);
                let sz = self.sample_volume_cached(*shift_z, vol, cache);
                let mut out = vec![0.0f32; size];
                let n = &self.noises[*noise as usize];
                for x in 0..vol.size_x {
                    let base_x = vol.block_x(x) as f64 * *xz_scale;
                    for z in 0..vol.size_z {
                        let base_z = vol.block_z(z) as f64 * *xz_scale;
                        for y in 0..vol.size_y {
                            let i = vol.index(x, y, z);
                            let noise_x = base_x + sx[i] as f64;
                            let noise_y = vol.block_y(y) as f64 * *y_scale + sy[i] as f64;
                            let noise_z = base_z + sz[i] as f64;
                            out[i] = n.get(noise_x, noise_y, noise_z);
                        }
                    }
                }
                out
            }
            Expr::OldBlendedNoise { .. } => {
                let sampler = self.blended[idx as usize].as_ref().unwrap();
                let mut out = vec![0.0f32; size];
                for x in 0..vol.size_x {
                    let bx = vol.block_x(x);
                    for z in 0..vol.size_z {
                        let bz = vol.block_z(z);
                        for y in 0..vol.size_y {
                            out[vol.index(x, y, z)] =
                                sampler.sample_volume_point(bx, vol.block_y(y), bz);
                        }
                    }
                }
                out
            }
            Expr::DistanceToPoint {
                x: px,
                y: py,
                z: pz,
                metric,
            } => {
                let mut out = vec![0.0f32; size];
                for x in 0..vol.size_x {
                    let bx = vol.block_x(x);
                    for z in 0..vol.size_z {
                        let bz = vol.block_z(z);
                        for y in 0..vol.size_y {
                            let by = vol.block_y(y);
                            out[vol.index(x, y, z)] =
                                Self::distance_to_point_value(bx, by, bz, *px, *py, *pz, *metric);
                        }
                    }
                }
                out
            }
            Expr::EndOuterIslands => {
                let mut out = vec![0.0f32; size];
                for x in 0..vol.size_x {
                    let bx = vol.block_x(x);
                    for z in 0..vol.size_z {
                        let bz = vol.block_z(z);
                        let value = self.end_outer_islands_value(bx, bz);
                        let start = vol.index(x, 0, z);
                        for y in 0..vol.size_y as usize {
                            out[start + y] = value;
                        }
                    }
                }
                out
            }
            Expr::Abs(i) => self
                .sample_volume_cached(*i, vol, cache)
                .into_iter()
                .map(f32::abs)
                .collect(),
            Expr::Square(i) => self
                .sample_volume_cached(*i, vol, cache)
                .into_iter()
                .map(square_f32)
                .collect(),
            Expr::Cube(i) => self
                .sample_volume_cached(*i, vol, cache)
                .into_iter()
                .map(|v| v * v * v)
                .collect(),
            Expr::Sqrt(i) => self
                .sample_volume_cached(*i, vol, cache)
                .into_iter()
                .map(sqrt_f32)
                .collect(),
            Expr::HalfNegative(i) => self
                .sample_volume_cached(*i, vol, cache)
                .into_iter()
                .map(|v| if v > 0.0 { v } else { v * 0.5 })
                .collect(),
            Expr::QuarterNegative(i) => self
                .sample_volume_cached(*i, vol, cache)
                .into_iter()
                .map(|v| if v > 0.0 { v } else { v * 0.25 })
                .collect(),
            Expr::Reciprocal(i) => self
                .sample_volume_cached(*i, vol, cache)
                .into_iter()
                .map(|v| 1.0 / v)
                .collect(),
            Expr::Negate(i) => self
                .sample_volume_cached(*i, vol, cache)
                .into_iter()
                .map(|v| -v)
                .collect(),
            Expr::Squeeze(i) => self
                .sample_volume_cached(*i, vol, cache)
                .into_iter()
                .map(|v| {
                    let c = clamp_f32(v, -1.0, 1.0);
                    c / 2.0 - (c * c * c) / 24.0
                })
                .collect(),
            Expr::Log(i) => self
                .sample_volume_cached(*i, vol, cache)
                .into_iter()
                .map(|v| f64_to_f32(libm::log(v as f64)))
                .collect(),
            Expr::Sign(i) => self
                .sample_volume_cached(*i, vol, cache)
                .into_iter()
                .map(|v| {
                    if v == 0.0 {
                        0.0
                    } else if v.is_nan() {
                        f32::NAN
                    } else if v > 0.0 {
                        1.0
                    } else {
                        -1.0
                    }
                })
                .collect(),
            Expr::Add(a, b) => {
                let mut left = self.sample_volume_cached(*a, vol, cache);
                let right = self.sample_volume_cached(*b, vol, cache);
                for i in 0..size {
                    left[i] += right[i];
                }
                left
            }
            Expr::Sub(a, b) => {
                let mut left = self.sample_volume_cached(*a, vol, cache);
                let right = self.sample_volume_cached(*b, vol, cache);
                for i in 0..size {
                    left[i] -= right[i];
                }
                left
            }
            Expr::Mul(a, b) => {
                let mut left = self.sample_volume_cached(*a, vol, cache);
                let right = self.sample_volume_cached(*b, vol, cache);
                for i in 0..size {
                    left[i] *= right[i];
                }
                left
            }
            Expr::Div(a, b) => {
                let mut left = self.sample_volume_cached(*a, vol, cache);
                let right = self.sample_volume_cached(*b, vol, cache);
                for i in 0..size {
                    left[i] /= right[i];
                }
                left
            }
            Expr::Min(a, b) => {
                let mut left = self.sample_volume_cached(*a, vol, cache);
                let right = self.sample_volume_cached(*b, vol, cache);
                for (l, r) in left.iter_mut().zip(&right) {
                    if *r < *l {
                        *l = *r;
                    }
                }
                left
            }
            Expr::Max(a, b) => {
                let mut left = self.sample_volume_cached(*a, vol, cache);
                let right = self.sample_volume_cached(*b, vol, cache);
                for i in 0..size {
                    if right[i] > left[i] {
                        left[i] = right[i];
                    }
                }
                left
            }
            Expr::Pow(a, b) => {
                let base = self.sample_volume_cached(*a, vol, cache);
                let exp = self.sample_volume_cached(*b, vol, cache);
                base.into_iter()
                    .zip(exp)
                    .map(|(a, b)| f64_to_f32(libm::pow(a as f64, b as f64)))
                    .collect()
            }
            Expr::Clamp(i, min, max) => self
                .sample_volume_cached(*i, vol, cache)
                .into_iter()
                .map(|v| clamp_f32(v, *min, *max))
                .collect(),
            Expr::Lerp(alpha, first, second) => {
                let a = self.sample_volume_cached(*alpha, vol, cache);
                let f = self.sample_volume_cached(*first, vol, cache);
                let s = self.sample_volume_cached(*second, vol, cache);
                let mut out = vec![0.0f32; size];
                for i in 0..size {
                    out[i] = if a[i] == 0.0 {
                        f[i]
                    } else if a[i] == 1.0 {
                        s[i]
                    } else {
                        lerp_f32(a[i], f[i], s[i])
                    };
                }
                out
            }
            Expr::RangeChoice {
                input,
                min,
                max,
                when_in_range,
                when_out_of_range,
            } => {
                let inp = self.sample_volume_cached(*input, vol, cache);
                let mut need_in = false;
                let mut need_out = false;
                let mut flags = vec![false; size];
                for i in 0..size {
                    let in_range = inp[i] >= *min && inp[i] < *max;
                    flags[i] = in_range;
                    if in_range {
                        need_in = true;
                    } else {
                        need_out = true;
                    }
                }
                let when_in = if need_in {
                    Some(self.sample_volume_cached(*when_in_range, vol, cache))
                } else {
                    None
                };
                let when_out = if need_out {
                    Some(self.sample_volume_cached(*when_out_of_range, vol, cache))
                } else {
                    None
                };
                let mut out = vec![0.0f32; size];
                for i in 0..size {
                    out[i] = if flags[i] {
                        when_in.as_ref().unwrap()[i]
                    } else {
                        when_out.as_ref().unwrap()[i]
                    };
                }
                out
            }
            Expr::IntervalSelect {
                input,
                thresholds,
                functions,
            } => {
                let inp = self.sample_volume_cached(*input, vol, cache);
                let mut selected = vec![0usize; size];
                let mut needed = BTreeSet::new();
                for i in 0..size {
                    let v = inp[i];
                    let mut sel = functions.len() - 1;
                    for (j, t) in thresholds.iter().enumerate() {
                        if v < *t {
                            sel = j;
                            break;
                        }
                    }
                    selected[i] = sel;
                    needed.insert(sel);
                }
                let mut sampled: Vec<Option<Vec<f32>>> =
                    (0..functions.len()).map(|_| None).collect();
                for &sel in &needed {
                    sampled[sel] = Some(self.sample_volume_cached(functions[sel], vol, cache));
                }
                let mut out = vec![0.0f32; size];
                for i in 0..size {
                    out[i] = sampled[selected[i]].as_ref().unwrap()[i];
                }
                out
            }
            Expr::Spline { coordinate, points } => {
                let mut coord_nodes: Vec<u32> = Vec::new();
                collect_spline_coordinates(*coordinate, points, &mut coord_nodes);
                coord_nodes.sort_unstable();
                coord_nodes.dedup();
                let mut coord_values = Vec::with_capacity(coord_nodes.len());
                for c in coord_nodes {
                    coord_values.push((c, self.sample_volume_cached(c, vol, cache)));
                }
                let mut out = vec![0.0f32; size];
                for (i, out_i) in out.iter_mut().enumerate() {
                    *out_i = self.eval_spline_from_values(*coordinate, points, i, &coord_values);
                }
                out
            }
            Expr::Gradient { .. } | Expr::Upscale { .. } | Expr::Slice { .. } => {
                // Evaluate per point (gradient is pointwise; upscale/slice specialized below).
                match &EXPRS[idx as usize] {
                    Expr::Upscale {
                        input,
                        mode_x,
                        cell_x,
                        mode_y,
                        cell_y,
                        mode_z,
                        cell_z,
                    } => self.upscale_sample_volume(
                        *input, *mode_x, *cell_x, *mode_y, *cell_y, *mode_z, *cell_z, vol, cache,
                    ),
                    Expr::Gradient { axis, .. } => {
                        let mut out = vec![0.0f32; size];
                        for x in 0..vol.size_x {
                            for z in 0..vol.size_z {
                                for y in 0..vol.size_y {
                                    let i = vol.index(x, y, z);
                                    out[i] = self.eval_get(
                                        idx,
                                        vol.block_x(x),
                                        vol.block_y(y),
                                        vol.block_z(z),
                                    );
                                }
                            }
                        }
                        let _ = axis;
                        out
                    }
                    Expr::Slice {
                        axis,
                        coordinate,
                        input,
                    } => {
                        // Rare/unused explicit slice in overworld: evaluate at point with volume mode
                        let mut out = vec![0.0f32; size];
                        for x in 0..vol.size_x {
                            for z in 0..vol.size_z {
                                for y in 0..vol.size_y {
                                    let (mut bx, mut by, mut bz) =
                                        (vol.block_x(x), vol.block_y(y), vol.block_z(z));
                                    match *axis {
                                        0 => bx = *coordinate,
                                        1 => by = *coordinate,
                                        _ => bz = *coordinate,
                                    }
                                    let i = vol.index(x, y, z);
                                    out[i] = self.eval_get(*input, bx, by, bz);
                                }
                            }
                        }
                        out
                    }
                    _ => unreachable!(),
                }
            }
            Expr::BlendDensity(i) => self.sample_volume_cached(*i, vol, cache),
            Expr::FindTopSurface {
                density,
                upper_bound,
                lower_bound,
                cell_height,
            } => {
                // SliceFunction.YSampler(0) around FindTopSurface.Sampler
                let sample_vol = Volume::with_steps(
                    vol.size_x, 1, vol.size_z, vol.min_x, 0, vol.min_z, vol.step_x, vol.step_y,
                    vol.step_z,
                );
                let upper = self.sample_volume_cached(*upper_bound, &sample_vol, cache);
                let mut surfaces = vec![0.0f32; (sample_vol.size_x * sample_vol.size_z) as usize];
                for x in 0..sample_vol.size_x {
                    for z in 0..sample_vol.size_z {
                        let i = sample_vol.index(x, 0, z);
                        surfaces[(x * sample_vol.size_z + z) as usize] = self.find_surface_from(
                            *density,
                            sample_vol.block_x(x),
                            sample_vol.block_z(z),
                            upper[i],
                            *lower_bound,
                            *cell_height,
                        )
                            as f32;
                    }
                }
                let mut out = vec![0.0f32; size];
                for x in 0..vol.size_x {
                    for z in 0..vol.size_z {
                        let v = surfaces[(x * vol.size_z + z) as usize];
                        for y in 0..vol.size_y {
                            out[vol.index(x, y, z)] = v;
                        }
                    }
                }
                out
            }
            Expr::ShiftA { noise } => {
                let n = &self.noises[*noise as usize];
                let mut out = vec![0.0f32; size];
                for x in 0..vol.size_x {
                    let bx = vol.block_x(x);
                    for z in 0..vol.size_z {
                        let bz = vol.block_z(z);
                        for y in 0..vol.size_y {
                            let by = vol.block_y(y);
                            out[vol.index(x, y, z)] =
                                n.add_to_volume_point(bx, by, bz, 0.25, 0.0, 1.0) * 4.0;
                        }
                    }
                }
                out
            }
            Expr::ShiftB { noise } => {
                let n = &self.noises[*noise as usize];
                let mut out = vec![0.0f32; size];
                for x in 0..vol.size_x {
                    let bx = vol.block_x(x);
                    for z in 0..vol.size_z {
                        let bz = vol.block_z(z);
                        for y in 0..vol.size_y {
                            let by = vol.block_y(y);
                            out[vol.index(x, y, z)] =
                                n.add_to_volume_point(bz, bx, 0, 0.25, 0.25, 4.0);
                            let _ = by;
                        }
                    }
                }
                out
            }
            Expr::Shift { noise } => {
                let n = &self.noises[*noise as usize];
                let mut out = vec![0.0f32; size];
                for x in 0..vol.size_x {
                    for z in 0..vol.size_z {
                        for y in 0..vol.size_y {
                            out[vol.index(x, y, z)] = n.add_to_volume_point(
                                vol.block_x(x),
                                vol.block_y(y),
                                vol.block_z(z),
                                0.25,
                                0.25,
                                4.0,
                            );
                        }
                    }
                }
                out
            }
            Expr::BlendAlpha => vec![1.0f32; size],
            Expr::BlendOffset => vec![0.0f32; size],
            Expr::Beardifier => {
                let beard = self.beardifier.borrow();
                let mut out = vec![0.0f32; size];
                if let Some(b) = beard.as_ref() {
                    for x in 0..vol.size_x {
                        let bx = vol.block_x(x);
                        for z in 0..vol.size_z {
                            let bz = vol.block_z(z);
                            for y in 0..vol.size_y {
                                let by = vol.block_y(y);
                                out[vol.index(x, y, z)] = b.sample_value(bx, by, bz);
                            }
                        }
                    }
                }
                out
            }
            Expr::DomainWarp {
                input,
                offset_x,
                offset_y,
                offset_z,
            } => {
                let mut out = vec![0.0f32; size];
                for x in 0..vol.size_x {
                    for z in 0..vol.size_z {
                        for y in 0..vol.size_y {
                            let bx = vol.block_x(x);
                            let by = vol.block_y(y);
                            let bz = vol.block_z(z);
                            let ox = self.eval_get(*offset_x, bx, by, bz) as i32;
                            let oy = self.eval_get(*offset_y, bx, by, bz) as i32;
                            let oz = self.eval_get(*offset_z, bx, by, bz) as i32;
                            out[vol.index(x, y, z)] =
                                self.eval_get(*input, bx + ox, by + oy, bz + oz);
                        }
                    }
                }
                out
            }
            Expr::Cache(_) => unreachable!("caches are handled before the match"),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn upscale_sample_volume(
        &self,
        input: u32,
        mode_x: u8,
        cell_x: u8,
        mode_y: u8,
        cell_y: u8,
        mode_z: u8,
        cell_z: u8,
        vol: &Volume,
        cache: &mut BTreeMap<(u32, Volume), Vec<f32>>,
    ) -> Vec<f32> {
        let px = plan_upsample(mode_x, cell_x as i32, vol.min_x, vol.size_x, vol.step_x).unwrap();
        let py = plan_upsample(mode_y, cell_y as i32, vol.min_y, vol.size_y, vol.step_y).unwrap();
        let pz = plan_upsample(mode_z, cell_z as i32, vol.min_z, vol.size_z, vol.step_z).unwrap();
        if px.exactly_aligned && py.exactly_aligned && pz.exactly_aligned {
            return self.sample_volume_cached(input, vol, cache);
        }
        let cell_vol = Volume::with_steps(
            px.cell_sample_count,
            py.cell_sample_count,
            pz.cell_sample_count,
            px.cell_sample_min_block,
            py.cell_sample_min_block,
            pz.cell_sample_min_block,
            px.cell_sample_step,
            py.cell_sample_step,
            pz.cell_sample_step,
        );
        let cell_buffer = self.sample_volume_cached(input, &cell_vol, cache);
        // linear-only implementation matching PolymorphicUpscaler (all 26.4 overworld upscales are linear)
        assert!(
            mode_x == 1 && mode_y == 1 && mode_z == 1,
            "only linear upscaling is used by 26.4 overworld"
        );
        let sample_count_x = 2;
        let sample_count_y = 2;
        let sample_count_z = 2;
        let stride_y = 1;
        let stride_z = sample_count_y;
        let stride_x = sample_count_z * sample_count_y;
        let cell_size_x = cell_x as i32;
        let cell_size_y = cell_y as i32;
        let cell_size_z = cell_z as i32;
        let cell_size_y_inv = 1.0f32 / cell_size_y as f32;
        let mut out = vec![0.0f32; vol.size()];
        let mut samples = [0.0f32; 8];
        let mut scratch_x = [0.0f32; 4];
        let mut scratch_z = [0.0f32; 2];
        for cell_z_idx in 0..pz.cell_output_count {
            let cell_output_z = pz.min_cell_output + cell_z_idx * cell_size_z;
            for cell_x_idx in 0..px.cell_output_count {
                let cell_output_x = px.min_cell_output + cell_x_idx * cell_size_x;
                for sample_offset_x in 0..sample_count_x {
                    let sample_x = (cell_x_idx + sample_offset_x).min(cell_vol.size_x - 1);
                    for sample_offset_z in 0..sample_count_z {
                        let sample_z = (cell_z_idx + sample_offset_z).min(cell_vol.size_z - 1);
                        for sample_offset_y in 0..sample_count_y {
                            let sample_y = sample_offset_y.min(cell_vol.size_y - 1);
                            let sample_index = (sample_offset_x * stride_x
                                + sample_offset_y * stride_y
                                + sample_offset_z * stride_z)
                                as usize;
                            samples[sample_index] =
                                cell_buffer[cell_vol.index(sample_x, sample_y, sample_z)];
                        }
                    }
                }
                fill_cell_linear(
                    &mut out,
                    vol,
                    &mut samples,
                    &mut scratch_x,
                    &mut scratch_z,
                    cell_output_x,
                    py.min_cell_output,
                    cell_output_z,
                    cell_size_x,
                    cell_size_y,
                    cell_size_z,
                    cell_size_y_inv,
                );
                for cell_y_idx in 1..py.cell_output_count {
                    let cell_output_y = py.min_cell_output + cell_y_idx * cell_size_y;
                    let new_sample_offset_y = sample_count_y - 1;
                    let new_sample_y = (cell_y_idx + new_sample_offset_y).min(cell_vol.size_y - 1);
                    for sample_offset_x in 0..sample_count_x {
                        let sample_x = (cell_x_idx + sample_offset_x).min(cell_vol.size_x - 1);
                        for sample_offset_z in 0..sample_count_z {
                            let sample_z = (cell_z_idx + sample_offset_z).min(cell_vol.size_z - 1);
                            let sample_column_index =
                                (sample_offset_x * stride_x + sample_offset_z * stride_z) as usize;
                            for sample_offset_y in 1..sample_count_y {
                                let sample_index =
                                    sample_column_index + (sample_offset_y * stride_y) as usize;
                                samples[sample_index - stride_y as usize] = samples[sample_index];
                            }
                            samples
                                [sample_column_index + (new_sample_offset_y * stride_y) as usize] =
                                cell_buffer[cell_vol.index(sample_x, new_sample_y, sample_z)];
                        }
                    }
                    fill_cell_linear(
                        &mut out,
                        vol,
                        &mut samples,
                        &mut scratch_x,
                        &mut scratch_z,
                        cell_output_x,
                        cell_output_y,
                        cell_output_z,
                        cell_size_x,
                        cell_size_y,
                        cell_size_z,
                        cell_size_y_inv,
                    );
                }
            }
        }
        out
    }
}

#[allow(clippy::too_many_arguments)]
fn fill_cell_linear(
    output: &mut [f32],
    output_volume: &Volume,
    samples: &mut [f32; 8],
    scratch_x: &mut [f32; 4],
    scratch_z: &mut [f32; 2],
    cell_output_x: i32,
    cell_output_y: i32,
    cell_output_z: i32,
    cell_size_x: i32,
    cell_size_y: i32,
    cell_size_z: i32,
    cell_size_y_inv: f32,
) {
    let x0 = if cell_size_x == 1 {
        0
    } else {
        0.max(-cell_output_x)
    };
    let y0 = if cell_size_y == 1 {
        0
    } else {
        0.max(-cell_output_y)
    };
    let z0 = if cell_size_z == 1 {
        0
    } else {
        0.max(-cell_output_z)
    };
    let x1 = if cell_size_x == 1 {
        0
    } else {
        cell_size_x.min(output_volume.size_x - cell_output_x) - 1
    };
    let y1 = if cell_size_y == 1 {
        0
    } else {
        cell_size_y.min(output_volume.size_y - cell_output_y) - 1
    };
    let z1 = if cell_size_z == 1 {
        0
    } else {
        cell_size_z.min(output_volume.size_z - cell_output_z) - 1
    };
    let stride_x = output_volume.stride_x();
    let stride_z = output_volume.stride_z();
    let mut output_index =
        output_volume.index(cell_output_x + x0, cell_output_y + y0, cell_output_z + z0) as i32;
    for x in x0..=x1 {
        let alpha = x as f32 / cell_size_x as f32;
        let c1 = 1.0 - alpha;
        let c2 = alpha;
        for i in 0..4 {
            scratch_x[i] = c1 * samples[i] + c2 * samples[i + 4];
        }
        let mut idx = output_index;
        for z in z0..=z1 {
            let alpha_z = z as f32 / cell_size_z as f32;
            let cz1 = 1.0 - alpha_z;
            let cz2 = alpha_z;
            for i in 0..2 {
                scratch_z[i] = cz1 * scratch_x[i] + cz2 * scratch_x[i + 2];
            }
            let v0 = scratch_z[0];
            let v1 = scratch_z[1];
            let value_step = (v1 - v0) * cell_size_y_inv;
            for y in y0..=y1 {
                output[idx as usize] = v0 + value_step * y as f32;
                idx += 1;
            }
            idx += stride_z - (y1 - y0 + 1);
            let _ = stride_z;
        }
        let _ = stride_x;
        output_index += stride_x;
    }
}

#[derive(Clone, Copy)]
struct AxisPlan {
    exactly_aligned: bool,
    cell_sample_count: i32,
    cell_sample_min_block: i32,
    cell_sample_step: i32,
    cell_output_count: i32,
    min_cell_output: i32,
}

fn mode_exact_on_vertex(mode: u8) -> bool {
    mode != 4
}
fn mode_samples_before(mode: u8) -> i32 {
    match mode {
        3 | 4 => 1,
        _ => 0,
    }
}
fn mode_samples_after(mode: u8) -> i32 {
    match mode {
        0 => 0,
        1 | 2 => 1,
        3 | 4 => 2,
        _ => 1,
    }
}
fn mode_sample_count(mode: u8) -> i32 {
    mode_samples_before(mode) + 1 + mode_samples_after(mode)
}

fn linear_coeff(in_cell: i32, cell_size: i32, mode: u8) -> (f32, f32) {
    match mode {
        0 => (1.0, 0.0),
        1 => {
            let alpha = in_cell as f32 / cell_size as f32;
            (1.0 - alpha, alpha)
        }
        _ => {
            let alpha = in_cell as f32 / cell_size as f32;
            (1.0 - alpha, alpha)
        }
    }
}

fn plan_upsample(
    mode: u8,
    cell_size: i32,
    output_min_block: i32,
    output_size: i32,
    mut output_step: i32,
) -> Option<AxisPlan> {
    if output_size == 1 {
        output_step = cell_size;
    }
    let output_max_block = output_min_block + (output_size - 1) * output_step;
    let min_vertex_aligned = output_min_block % cell_size == 0;
    let max_vertex_aligned = output_max_block % cell_size == 0;
    let cell_divides_output = output_step % cell_size == 0;
    if cell_divides_output && min_vertex_aligned && mode_exact_on_vertex(mode) {
        return Some(AxisPlan {
            exactly_aligned: true,
            cell_sample_count: output_size,
            cell_sample_min_block: output_min_block,
            cell_sample_step: output_step,
            cell_output_count: output_size,
            min_cell_output: 0,
        });
    }
    let output_divides_cell = cell_size % output_step == 0;
    if !output_divides_cell {
        return None;
    }
    let min_cell = floor_div_i32(output_min_block, cell_size);
    let max_cell = floor_div_i32(output_max_block, cell_size);
    let min_sample_cell = min_cell - mode_samples_before(mode);
    let adjustment = if mode_exact_on_vertex(mode) && max_vertex_aligned {
        1
    } else {
        0
    };
    let max_sample_cell = max_cell + (mode_samples_after(mode) - adjustment).max(0);
    let min_cell_block_relative = min_cell * cell_size - output_min_block;
    let (min_cell_output, cell_size_output) = if output_step != 1 && output_size != 1 {
        if min_cell_block_relative % output_step != 0 {
            return None;
        }
        (
            min_cell_block_relative / output_step,
            cell_size / output_step,
        )
    } else {
        (min_cell_block_relative, cell_size)
    };
    let _ = cell_size_output;
    Some(AxisPlan {
        exactly_aligned: false,
        cell_sample_count: max_sample_cell - min_sample_cell + 1,
        cell_sample_min_block: min_sample_cell * cell_size,
        cell_sample_step: cell_size,
        cell_output_count: max_cell - min_cell + 1,
        min_cell_output,
    })
}

fn collect_spline_coordinates(coordinate: u32, points: &[SplinePoint], out: &mut Vec<u32>) {
    out.push(coordinate);
    for p in points {
        if let Expr::Spline {
            coordinate: c,
            points: ps,
        } = &EXPRS[p.value as usize]
        {
            collect_spline_coordinates(*c, ps, out);
        }
    }
}

fn clamp_int(v: i32, min: i32, max: i32) -> i32 {
    if v < min {
        min
    } else if v > max {
        max
    } else {
        v
    }
}

/// The overworld roots needed by the generator.
pub(crate) mod overworld_roots {
    use super::roots;
    pub(crate) const TEMPERATURE: u32 = roots::TEMPERATURE as u32;
    pub(crate) const VEGETATION: u32 = roots::VEGETATION as u32;
    pub(crate) const CONTINENTS: u32 = roots::CONTINENTS as u32;
    pub(crate) const EROSION: u32 = roots::EROSION as u32;
    pub(crate) const DEPTH: u32 = roots::DEPTH as u32;
    pub(crate) const RIDGES: u32 = roots::RIDGES as u32;
    pub(crate) const CHUNK_SURFACE_LEVEL: u32 = roots::CHUNK_SURFACE_LEVEL as u32;
    pub(crate) const FINAL_DENSITY: u32 = roots::FINAL_DENSITY as u32;
    #[allow(dead_code)]
    pub(crate) const PRELIMINARY_SURFACE_LEVEL: u32 = roots::PRELIMINARY_SURFACE_LEVEL as u32;
    #[allow(dead_code)]
    pub(crate) const SLOPED_CHEESE: u32 = roots::SLOPED_CHEESE as u32;
    #[allow(dead_code)]
    pub(crate) const BASE_3D_NOISE: u32 = roots::BASE_3D_NOISE as u32;
}

/// Nether / End noise router roots.
pub(crate) mod nether_roots {
    use super::roots;
    pub(crate) const TEMPERATURE: u32 = roots::NETHER_TEMPERATURE as u32;
    pub(crate) const VEGETATION: u32 = roots::NETHER_VEGETATION as u32;
    pub(crate) const CHUNK_SURFACE_LEVEL: u32 = roots::NETHER_CHUNK_SURFACE_LEVEL as u32;
    pub(crate) const FINAL_DENSITY: u32 = roots::NETHER_FINAL_DENSITY as u32;
}

pub(crate) mod end_roots {
    use super::roots;
    pub(crate) const EROSION: u32 = roots::END_EROSION as u32;
    pub(crate) const CHUNK_SURFACE_LEVEL: u32 = roots::END_CHUNK_SURFACE_LEVEL as u32;
    pub(crate) const FINAL_DENSITY: u32 = roots::END_FINAL_DENSITY as u32;
}
