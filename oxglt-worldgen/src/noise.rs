//! Minecraft 26.4.1 noise implementations (`PerlinNoise`, `SmearedPerlinNoise`,
//! `NormalNoise`, `NoiseStack` and `BlendedNoise`).

use alloc::vec::Vec;

use crate::generated::noise::NoiseDef;
use crate::math::{
    floor_f64, lerp3_f32, mth_floor_f64, smoothstep, square_f64, PositionalRandom, RandomSource,
};

const GRADIENT: [(i32, i32, i32); 16] = [
    (1, 1, 0),
    (-1, 1, 0),
    (1, -1, 0),
    (-1, -1, 0),
    (1, 0, 1),
    (-1, 0, 1),
    (1, 0, -1),
    (-1, 0, -1),
    (0, 1, 1),
    (0, -1, 1),
    (0, 1, -1),
    (0, -1, -1),
    (1, 1, 0),
    (0, -1, 1),
    (-1, 1, 0),
    (0, -1, -1),
];

const HALF_ROUND_OFF: f64 = 16_777_215.999_999_998;
const ROUND_OFF: f64 = 33_554_432.0;

#[inline]
fn wrap(mut x: f64) -> f64 {
    if !(-HALF_ROUND_OFF..HALF_ROUND_OFF).contains(&x) {
        x -= floor_f64(x / ROUND_OFF + 0.5) * ROUND_OFF;
    }
    x
}

#[derive(Clone, Copy)]
struct Gradient {
    x: i32,
    y: i32,
    z: i32,
}

impl Gradient {
    #[inline]
    fn dot_xz(self, x: f32, z: f32) -> f32 {
        (self.x as f32) * x + (self.z as f32) * z
    }
}

#[derive(Clone)]
pub struct GradientNoise {
    perms: [u8; 256],
    offset_x: f64,
    offset_y: f64,
    offset_z: f64,
}

impl GradientNoise {
    fn new(random: &mut dyn RandomSource, noise_offset_scale: f64) -> Self {
        let offset_x = random.next_double() * noise_offset_scale;
        let offset_y = random.next_double() * noise_offset_scale;
        let offset_z = random.next_double() * noise_offset_scale;
        let mut perms = [0u8; 256];
        for (i, p) in perms.iter_mut().enumerate() {
            *p = i as u8;
        }
        for i in 0..256 {
            let offset = random.next_int_bound((256 - i) as i32) as usize;
            perms.swap(i, offset + i);
        }
        Self {
            perms,
            offset_x,
            offset_y,
            offset_z,
        }
    }

    #[inline]
    fn permute(&self, x: i32) -> i32 {
        self.perms[(x & 0xFF) as usize] as i32
    }

    #[inline]
    fn permute_to_grad(&self, x: i32) -> Gradient {
        let g = GRADIENT[(self.permute(x) & 15) as usize];
        Gradient {
            x: g.0,
            y: g.1,
            z: g.2,
        }
    }

    #[inline]
    fn grad_dot(hash: i32, x: f32, y: f32, z: f32) -> f32 {
        let g = GRADIENT[(hash & 15) as usize];
        (g.0 as f32) * x + (g.1 as f32) * y + (g.2 as f32) * z
    }
}

/// `PerlinNoise`.
#[derive(Clone)]
pub struct PerlinNoise {
    base: GradientNoise,
}

impl PerlinNoise {
    fn new(random: &mut dyn RandomSource) -> Self {
        Self {
            base: GradientNoise::new(random, 256.0),
        }
    }

    fn get(&self, x: f64, y: f64, z: f64) -> f32 {
        let x = wrap(x) + self.base.offset_x;
        let y = wrap(y) + self.base.offset_y;
        let z = wrap(z) + self.base.offset_z;
        let floor_x = mth_floor_f64(x);
        let floor_y = mth_floor_f64(y);
        let floor_z = mth_floor_f64(z);
        let relative_x = (x - floor_x as f64) as f32;
        let relative_y = (y - floor_y as f64) as f32;
        let relative_z = (z - floor_z as f64) as f32;
        self.sample_and_lerp(
            floor_x, floor_y, floor_z, relative_x, relative_y, relative_z, relative_y,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn sample_and_lerp(
        &self,
        x: i32,
        y: i32,
        z: i32,
        relative_x: f32,
        relative_y: f32,
        relative_z: f32,
        original_relative_y: f32,
    ) -> f32 {
        let x0 = self.base.permute(x);
        let x1 = self.base.permute(x + 1);
        let xy00 = self.base.permute(x0 + y);
        let xy01 = self.base.permute(x0 + y + 1);
        let xy10 = self.base.permute(x1 + y);
        let xy11 = self.base.permute(x1 + y + 1);
        let d000 = GradientNoise::grad_dot(
            self.base.permute(xy00 + z),
            relative_x,
            relative_y,
            relative_z,
        );
        let d100 = GradientNoise::grad_dot(
            self.base.permute(xy10 + z),
            relative_x - 1.0,
            relative_y,
            relative_z,
        );
        let d010 = GradientNoise::grad_dot(
            self.base.permute(xy01 + z),
            relative_x,
            relative_y - 1.0,
            relative_z,
        );
        let d110 = GradientNoise::grad_dot(
            self.base.permute(xy11 + z),
            relative_x - 1.0,
            relative_y - 1.0,
            relative_z,
        );
        let d001 = GradientNoise::grad_dot(
            self.base.permute(xy00 + z + 1),
            relative_x,
            relative_y,
            relative_z - 1.0,
        );
        let d101 = GradientNoise::grad_dot(
            self.base.permute(xy10 + z + 1),
            relative_x - 1.0,
            relative_y,
            relative_z - 1.0,
        );
        let d011 = GradientNoise::grad_dot(
            self.base.permute(xy01 + z + 1),
            relative_x,
            relative_y - 1.0,
            relative_z - 1.0,
        );
        let d111 = GradientNoise::grad_dot(
            self.base.permute(xy11 + z + 1),
            relative_x - 1.0,
            relative_y - 1.0,
            relative_z - 1.0,
        );
        let alpha_x = smoothstep(relative_x);
        let alpha_y = smoothstep(original_relative_y);
        let alpha_z = smoothstep(relative_z);
        lerp3_f32(
            alpha_x, alpha_y, alpha_z, d000, d100, d010, d110, d001, d101, d011, d111,
        )
    }

    /// Single-point equivalent of `PerlinNoise.addToVolume`.
    #[allow(clippy::too_many_arguments)]
    fn add_to_volume_point(
        &self,
        block_x: i32,
        block_y: i32,
        block_z: i32,
        xz_scale: f64,
        y_scale: f64,
        amplitude: f32,
    ) -> f32 {
        let x = wrap(block_x as f64 * xz_scale) + self.base.offset_x;
        let floor_x = mth_floor_f64(x);
        let relative_x = (x - floor_x as f64) as f32;
        let x0 = self.base.permute(floor_x);
        let x1 = self.base.permute(floor_x + 1);
        let alpha_x = smoothstep(relative_x);

        let z = wrap(block_z as f64 * xz_scale) + self.base.offset_z;
        let floor_z = mth_floor_f64(z);
        let relative_z = (z - floor_z as f64) as f32;
        let alpha_z = smoothstep(relative_z);

        let y = wrap(block_y as f64 * y_scale) + self.base.offset_y;
        let floor_y = mth_floor_f64(y);
        let relative_y = (y - floor_y as f64) as f32;
        let alpha_y = smoothstep(relative_y);

        let xy00 = self.base.permute(x0 + floor_y);
        let xy01 = self.base.permute(x0 + floor_y + 1);
        let xy10 = self.base.permute(x1 + floor_y);
        let xy11 = self.base.permute(x1 + floor_y + 1);
        let g000 = self.base.permute_to_grad(xy00 + floor_z);
        let g100 = self.base.permute_to_grad(xy10 + floor_z);
        let g010 = self.base.permute_to_grad(xy01 + floor_z);
        let g110 = self.base.permute_to_grad(xy11 + floor_z);
        let g001 = self.base.permute_to_grad(xy00 + floor_z + 1);
        let g101 = self.base.permute_to_grad(xy10 + floor_z + 1);
        let g011 = self.base.permute_to_grad(xy01 + floor_z + 1);
        let g111 = self.base.permute_to_grad(xy11 + floor_z + 1);
        let d000 = g000.dot_xz(relative_x, relative_z) + (g000.y as f32) * relative_y;
        let d100 = g100.dot_xz(relative_x - 1.0, relative_z) + (g100.y as f32) * relative_y;
        let d010 = g010.dot_xz(relative_x, relative_z) + (g010.y as f32) * (relative_y - 1.0);
        let d110 = g110.dot_xz(relative_x - 1.0, relative_z) + (g110.y as f32) * (relative_y - 1.0);
        let d001 = g001.dot_xz(relative_x, relative_z - 1.0) + (g001.y as f32) * relative_y;
        let d101 = g101.dot_xz(relative_x - 1.0, relative_z - 1.0) + (g101.y as f32) * relative_y;
        let d011 = g011.dot_xz(relative_x, relative_z - 1.0) + (g011.y as f32) * (relative_y - 1.0);
        let d111 =
            g111.dot_xz(relative_x - 1.0, relative_z - 1.0) + (g111.y as f32) * (relative_y - 1.0);
        amplitude
            * lerp3_f32(
                alpha_x, alpha_y, alpha_z, d000, d100, d010, d110, d001, d101, d011, d111,
            )
    }
}

/// `SimplexNoise` (2D path used by biome temperature modifiers).
#[derive(Clone)]
pub struct SimplexNoise {
    base: GradientNoise,
}

impl SimplexNoise {
    pub(crate) fn new(random: &mut dyn RandomSource, discard_noise_offset: bool) -> Self {
        Self {
            base: GradientNoise::new(random, if discard_noise_offset { 0.0 } else { 256.0 }),
        }
    }

    fn corner_noise_2d(index: i32, x: f64, y: f64, base: f64) -> f64 {
        let mut t0 = base - x * x - y * y;
        if t0 < 0.0 {
            0.0
        } else {
            t0 *= t0;
            let g = GRADIENT[index as usize];
            t0 * t0 * ((g.0 as f64) * x + (g.1 as f64) * y)
        }
    }

    pub(crate) fn get_2d(&self, xin: f64, yin: f64) -> f32 {
        let sqrt_3 = libm::sqrt(3.0);
        let f2 = 0.5 * (sqrt_3 - 1.0);
        let g2 = (3.0 - sqrt_3) / 6.0;
        let xin = xin + self.base.offset_x;
        let yin = yin + self.base.offset_y;
        let s = (xin + yin) * f2;
        let i = mth_floor_f64(xin + s);
        let j = mth_floor_f64(yin + s);
        let t = (i + j) as f64 * g2;
        let x0 = xin - (i as f64 - t);
        let y0 = yin - (j as f64 - t);
        let (i1, j1) = if x0 > y0 { (1, 0) } else { (0, 1) };
        let x1 = x0 - i1 as f64 + g2;
        let y1 = y0 - j1 as f64 + g2;
        let x2 = x0 - 1.0 + 2.0 * g2;
        let y2 = y0 - 1.0 + 2.0 * g2;
        let ii = i & 0xFF;
        let jj = j & 0xFF;
        let gi0 = (self.base.permute(ii + self.base.permute(jj)) % 12) as usize;
        let gi1 = (self.base.permute(ii + i1 + self.base.permute(jj + j1)) % 12) as usize;
        let gi2 = (self.base.permute(ii + 1 + self.base.permute(jj + 1)) % 12) as usize;
        let n0 = Self::corner_noise_2d(gi0 as i32, x0, y0, 0.5);
        let n1 = Self::corner_noise_2d(gi1 as i32, x1, y1, 0.5);
        let n2 = Self::corner_noise_2d(gi2 as i32, x2, y2, 0.5);
        (70.0 * (n0 + n1 + n2)) as f32
    }
}

/// `SmearedPerlinNoise` (used by `BlendedNoise`).
#[derive(Clone)]
pub struct SmearedPerlinNoise {
    base: GradientNoise,
    fudge_y_scale: f64,
}

impl SmearedPerlinNoise {
    fn new(random: &mut dyn RandomSource, fudge_y_scale: f64) -> Self {
        Self {
            base: GradientNoise::new(random, 256.0),
            fudge_y_scale,
        }
    }

    fn compute_fudge_y(&self, original_y: f64, relative_y: f64) -> f64 {
        let fudge_limit = if original_y >= 0.0 && original_y < relative_y {
            original_y
        } else {
            relative_y
        };
        floor_f64(fudge_limit / self.fudge_y_scale + 1.0e-7f32 as f64) * self.fudge_y_scale
    }

    fn get(&self, _x: f64, _y: f64, _z: f64) -> f32 {
        let x = wrap(_x) + self.base.offset_x;
        let y = wrap(_y) + self.base.offset_y;
        let z = wrap(_z) + self.base.offset_z;
        let floor_x = mth_floor_f64(x);
        let floor_y = mth_floor_f64(y);
        let floor_z = mth_floor_f64(z);
        let relative_x = (x - floor_x as f64) as f32;
        let relative_y = y - floor_y as f64;
        let relative_z = (z - floor_z as f64) as f32;
        let fudged_relative_y = (relative_y - self.compute_fudge_y(_y, relative_y)) as f32;
        let x0 = self.base.permute(floor_x);
        let x1 = self.base.permute(floor_x + 1);
        let xy00 = self.base.permute(x0 + floor_y);
        let xy01 = self.base.permute(x0 + floor_y + 1);
        let xy10 = self.base.permute(x1 + floor_y);
        let xy11 = self.base.permute(x1 + floor_y + 1);
        let d000 = GradientNoise::grad_dot(
            self.base.permute(xy00 + floor_z),
            relative_x,
            fudged_relative_y,
            relative_z,
        );
        let d100 = GradientNoise::grad_dot(
            self.base.permute(xy10 + floor_z),
            relative_x - 1.0,
            fudged_relative_y,
            relative_z,
        );
        let d010 = GradientNoise::grad_dot(
            self.base.permute(xy01 + floor_z),
            relative_x,
            fudged_relative_y - 1.0,
            relative_z,
        );
        let d110 = GradientNoise::grad_dot(
            self.base.permute(xy11 + floor_z),
            relative_x - 1.0,
            fudged_relative_y - 1.0,
            relative_z,
        );
        let d001 = GradientNoise::grad_dot(
            self.base.permute(xy00 + floor_z + 1),
            relative_x,
            fudged_relative_y,
            relative_z - 1.0,
        );
        let d101 = GradientNoise::grad_dot(
            self.base.permute(xy10 + floor_z + 1),
            relative_x - 1.0,
            fudged_relative_y,
            relative_z - 1.0,
        );
        let d011 = GradientNoise::grad_dot(
            self.base.permute(xy01 + floor_z + 1),
            relative_x,
            fudged_relative_y - 1.0,
            relative_z - 1.0,
        );
        let d111 = GradientNoise::grad_dot(
            self.base.permute(xy11 + floor_z + 1),
            relative_x - 1.0,
            fudged_relative_y - 1.0,
            relative_z - 1.0,
        );
        let alpha_x = smoothstep(relative_x);
        let alpha_y = smoothstep(relative_y as f32);
        let alpha_z = smoothstep(relative_z);
        lerp3_f32(
            alpha_x, alpha_y, alpha_z, d000, d100, d010, d110, d001, d101, d011, d111,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn add_to_volume_point(
        &self,
        block_x: i32,
        block_y: i32,
        block_z: i32,
        xz_scale: f64,
        y_scale: f64,
        amplitude: f32,
    ) -> f32 {
        let x = wrap(block_x as f64 * xz_scale) + self.base.offset_x;
        let floor_x = mth_floor_f64(x);
        let relative_x = (x - floor_x as f64) as f32;
        let x0 = self.base.permute(floor_x);
        let x1 = self.base.permute(floor_x + 1);
        let alpha_x = smoothstep(relative_x);

        let z = wrap(block_z as f64 * xz_scale) + self.base.offset_z;
        let floor_z = mth_floor_f64(z);
        let relative_z = (z - floor_z as f64) as f32;
        let alpha_z = smoothstep(relative_z);

        let original_y = block_y as f64 * y_scale;
        let y = wrap(original_y) + self.base.offset_y;
        let floor_y = mth_floor_f64(y);
        let relative_y = y - floor_y as f64;
        let alpha_y = smoothstep(relative_y as f32);
        let fudged_relative_y = (relative_y - self.compute_fudge_y(original_y, relative_y)) as f32;

        let xy00 = self.base.permute(x0 + floor_y);
        let xy01 = self.base.permute(x0 + floor_y + 1);
        let xy10 = self.base.permute(x1 + floor_y);
        let xy11 = self.base.permute(x1 + floor_y + 1);
        let g000 = self.base.permute_to_grad(xy00 + floor_z);
        let g100 = self.base.permute_to_grad(xy10 + floor_z);
        let g010 = self.base.permute_to_grad(xy01 + floor_z);
        let g110 = self.base.permute_to_grad(xy11 + floor_z);
        let g001 = self.base.permute_to_grad(xy00 + floor_z + 1);
        let g101 = self.base.permute_to_grad(xy10 + floor_z + 1);
        let g011 = self.base.permute_to_grad(xy01 + floor_z + 1);
        let g111 = self.base.permute_to_grad(xy11 + floor_z + 1);
        let d000 = g000.dot_xz(relative_x, relative_z) + (g000.y as f32) * fudged_relative_y;
        let d100 = g100.dot_xz(relative_x - 1.0, relative_z) + (g100.y as f32) * fudged_relative_y;
        let d010 =
            g010.dot_xz(relative_x, relative_z) + (g010.y as f32) * (fudged_relative_y - 1.0);
        let d110 =
            g110.dot_xz(relative_x - 1.0, relative_z) + (g110.y as f32) * (fudged_relative_y - 1.0);
        let d001 = g001.dot_xz(relative_x, relative_z - 1.0) + (g001.y as f32) * fudged_relative_y;
        let d101 =
            g101.dot_xz(relative_x - 1.0, relative_z - 1.0) + (g101.y as f32) * fudged_relative_y;
        let d011 =
            g011.dot_xz(relative_x, relative_z - 1.0) + (g011.y as f32) * (fudged_relative_y - 1.0);
        let d111 = g111.dot_xz(relative_x - 1.0, relative_z - 1.0)
            + (g111.y as f32) * (fudged_relative_y - 1.0);
        amplitude
            * lerp3_f32(
                alpha_x, alpha_y, alpha_z, d000, d100, d010, d110, d001, d101, d011, d111,
            )
    }
}

#[derive(Clone)]
enum LayerNoise {
    Perlin(PerlinNoise),
    Smeared(SmearedPerlinNoise),
    Simplex(SimplexNoise),
}

#[derive(Clone)]
struct Layer {
    noise: LayerNoise,
    frequency: f64,
    amplitude: f32,
}

/// `NoiseStack`.
#[derive(Clone)]
pub struct NoiseStack {
    layers: Vec<Layer>,
}

impl NoiseStack {
    pub(crate) fn builder() -> NoiseStackBuilder {
        NoiseStackBuilder { layers: Vec::new() }
    }

    fn get(&self, x: f64, y: f64, z: f64) -> f32 {
        let mut value = 0.0f32;
        for layer in &self.layers {
            let frequency = layer.frequency;
            let v = match &layer.noise {
                LayerNoise::Perlin(n) => n.get(x * frequency, y * frequency, z * frequency),
                LayerNoise::Smeared(n) => n.get(x * frequency, y * frequency, z * frequency),
                LayerNoise::Simplex(_) => 0.0,
            };
            value += layer.amplitude * v;
        }
        value
    }

    pub(crate) fn get_2d(&self, x: f64, y: f64) -> f32 {
        let mut value = 0.0f32;
        for layer in &self.layers {
            let frequency = layer.frequency;
            let v = match &layer.noise {
                LayerNoise::Perlin(n) => n.get(x * frequency, 0.0, y * frequency),
                LayerNoise::Smeared(n) => n.get(x * frequency, 0.0, y * frequency),
                LayerNoise::Simplex(n) => n.get_2d(x * frequency, y * frequency),
            };
            value += layer.amplitude * v;
        }
        value
    }

    fn add_to_volume_point(
        &self,
        block_x: i32,
        block_y: i32,
        block_z: i32,
        xz_scale: f64,
        y_scale: f64,
        amplitude: f32,
    ) -> f32 {
        let mut value = 0.0f32;
        for layer in &self.layers {
            let frequency = layer.frequency;
            let v = match &layer.noise {
                LayerNoise::Perlin(n) => n.add_to_volume_point(
                    block_x,
                    block_y,
                    block_z,
                    xz_scale * frequency,
                    y_scale * frequency,
                    amplitude * layer.amplitude,
                ),
                LayerNoise::Smeared(n) => n.add_to_volume_point(
                    block_x,
                    block_y,
                    block_z,
                    xz_scale * frequency,
                    y_scale * frequency,
                    amplitude * layer.amplitude,
                ),
                LayerNoise::Simplex(_) => 0.0,
            };
            value += v;
        }
        value
    }

    #[allow(dead_code)]
    fn add_perlin(&mut self, noise: PerlinNoise, frequency: f64, amplitude: f32) {
        self.layers.push(Layer {
            noise: LayerNoise::Perlin(noise),
            frequency,
            amplitude,
        });
    }

    #[allow(dead_code)]
    fn add_smeared(&mut self, noise: SmearedPerlinNoise, frequency: f64, amplitude: f32) {
        self.layers.push(Layer {
            noise: LayerNoise::Smeared(noise),
            frequency,
            amplitude,
        });
    }

    #[allow(dead_code)]
    fn add_stack(&mut self, other: &NoiseStack, frequency: f64, amplitude: f32) {
        for layer in &other.layers {
            self.layers.push(Layer {
                noise: layer.noise.clone(),
                frequency: layer.frequency * frequency,
                amplitude: layer.amplitude * amplitude,
            });
        }
    }
}

pub(crate) struct NoiseStackBuilder {
    layers: Vec<Layer>,
}

impl NoiseStackBuilder {
    pub(crate) fn add_simplex(
        mut self,
        noise: SimplexNoise,
        frequency: f64,
        amplitude: f32,
    ) -> Self {
        self.layers.push(Layer {
            noise: LayerNoise::Simplex(noise),
            frequency,
            amplitude,
        });
        self
    }

    fn add_perlin(mut self, noise: PerlinNoise, frequency: f64, amplitude: f32) -> Self {
        self.layers.push(Layer {
            noise: LayerNoise::Perlin(noise),
            frequency,
            amplitude,
        });
        self
    }

    fn add_stack(mut self, other: &NoiseStack, frequency: f64, amplitude: f32) -> Self {
        for layer in &other.layers {
            self.layers.push(Layer {
                noise: layer.noise.clone(),
                frequency: layer.frequency * frequency,
                amplitude: layer.amplitude * amplitude,
            });
        }
        self
    }

    pub(crate) fn build(self) -> NoiseStack {
        NoiseStack {
            layers: self.layers,
        }
    }
}

const INPUT_FACTOR: f64 = 1.0181268882175227;
const TARGET_DEVIATION: f64 = 0.3333333333333333;

#[derive(Clone, Copy)]
struct OctaveInfo {
    octave_index: i32,
    frequency: f64,
    amplitude: f64,
}

impl OctaveInfo {
    fn abs_amplitude(self) -> f64 {
        self.amplitude.abs()
    }
}

fn get_amplitude_modifier(amplitudes: &[f64], index: usize) -> f64 {
    if amplitudes.is_empty() {
        1.0
    } else {
        amplitudes[index]
    }
}

fn estimate_deviation(octaves: &[OctaveInfo]) -> f64 {
    let mut variance = 0.0f64;
    for octave in octaves {
        let layer_deviation = 0.2702247831245211 * octave.abs_amplitude();
        variance += square_f64(layer_deviation);
    }
    libm::sqrt(variance)
}

fn compute_normalization_factor(target_amplitude: f64, octaves: &[OctaveInfo]) -> f64 {
    let input_deviation = estimate_deviation(octaves);
    if input_deviation == 0.0 {
        0.0
    } else {
        let input_sum_deviation = input_deviation * libm::sqrt(2.0);
        let target_deviation = target_amplitude * TARGET_DEVIATION;
        target_deviation / input_sum_deviation
    }
}

fn compute_parity_normalization_factor(
    base_amplitude: f64,
    octave_count: usize,
    modifiers: &[f64],
) -> f64 {
    let mut min_octave = i32::MAX;
    let mut max_octave = i32::MIN;
    for i in 0..octave_count {
        if get_amplitude_modifier(modifiers, i) != 0.0 {
            min_octave = min_octave.min(i as i32);
            max_octave = max_octave.max(i as i32);
        }
    }
    let span = max_octave - min_octave;
    let parity_expected_deviation = 0.1 * (1.0 + 1.0 / (span as f64 + 1.0));
    base_amplitude * 0.5 * TARGET_DEVIATION / parity_expected_deviation
}

/// A created `NormalNoise` instance: a stack of paired Perlin octaves.
#[derive(Clone)]
pub struct NormalNoise {
    stack: NoiseStack,
}

#[allow(dead_code)]
impl NormalNoise {
    pub(crate) fn create(def: &NoiseDef, random: &mut PositionalRandom) -> Self {
        let octave_count = def.octave_count as usize;
        let mut octaves: Vec<OctaveInfo> = Vec::with_capacity(octave_count);
        let mut frequency = libm::pow(2.0, def.base_octave as f64);
        let mut amplitude = def.base_amplitude;
        let normalize_any = def.normalize || def.legacy_normalize;
        if normalize_any {
            let pow_half_neg = libm::pow(0.5, -((octave_count as f64) - 1.0));
            let pow_half_neg_count = libm::pow(0.5, -(octave_count as f64)) - 1.0;
            amplitude = def.base_amplitude * (pow_half_neg / pow_half_neg_count);
        }
        for i in 0..octave_count {
            let modifier = get_amplitude_modifier(def.amplitudes, i);
            if modifier != 0.0 {
                let modified_amplitude = amplitude * modifier;
                octaves.push(OctaveInfo {
                    octave_index: def.base_octave + i as i32,
                    frequency,
                    amplitude: modified_amplitude,
                });
            }
            frequency *= 2.0;
            amplitude *= 0.5;
        }
        let abs_sum: f64 = octaves.iter().map(|o| o.abs_amplitude()).sum();
        let mut target_amplitude = abs_sum;
        let mut normalization_factor = compute_normalization_factor(target_amplitude, &octaves);
        if def.legacy_normalize && normalization_factor != 0.0 {
            let parity = compute_parity_normalization_factor(
                def.base_amplitude,
                octave_count,
                def.amplitudes,
            );
            target_amplitude *= parity / normalization_factor;
            normalization_factor = parity;
        }
        let _ = target_amplitude;

        let first_factory = random.fork_positional();
        let second_factory = random.fork_positional();
        let mut stack = NoiseStack::builder();
        let mut builder_layers: Vec<Layer> = Vec::new();
        for octave in &octaves {
            let octave_seed = alloc::format!("octave_{}", octave.octave_index);
            let mut first_random = first_factory.from_hash_of(&octave_seed);
            let mut second_random = second_factory.from_hash_of(&octave_seed);
            let first_noise = PerlinNoise::new(&mut first_random);
            let second_noise = PerlinNoise::new(&mut second_random);
            let value_factor = (normalization_factor * octave.amplitude) as f32;
            builder_layers.push(Layer {
                noise: LayerNoise::Perlin(first_noise),
                frequency: octave.frequency,
                amplitude: value_factor,
            });
            builder_layers.push(Layer {
                noise: LayerNoise::Perlin(second_noise),
                frequency: octave.frequency * INPUT_FACTOR,
                amplitude: value_factor,
            });
        }
        let _ = &mut stack;
        Self {
            stack: NoiseStack {
                layers: builder_layers,
            },
        }
    }

    /// `NormalNoise.createForLegacyNetherBiome(random)` (used for the two
    /// nether biome noises, seeded directly from the world seed).
    pub(crate) fn create_legacy_nether(def: &NoiseDef, random: &mut dyn RandomSource) -> Self {
        let octave_count = def.octave_count as usize;
        let mut octaves: Vec<OctaveInfo> = Vec::with_capacity(octave_count);
        let mut frequency = libm::pow(2.0, def.base_octave as f64);
        let mut amplitude = def.base_amplitude;
        let normalize_any = def.normalize || def.legacy_normalize;
        if normalize_any {
            let pow_half_neg = libm::pow(0.5, -((octave_count as f64) - 1.0));
            let pow_half_neg_count = libm::pow(0.5, -(octave_count as f64)) - 1.0;
            amplitude = def.base_amplitude * (pow_half_neg / pow_half_neg_count);
        }
        for i in 0..octave_count {
            let modifier = get_amplitude_modifier(def.amplitudes, i);
            if modifier != 0.0 {
                let modified_amplitude = amplitude * modifier;
                octaves.push(OctaveInfo {
                    octave_index: def.base_octave + i as i32,
                    frequency,
                    amplitude: modified_amplitude,
                });
            }
            frequency *= 2.0;
            amplitude *= 0.5;
        }
        let abs_sum: f64 = octaves.iter().map(|o| o.abs_amplitude()).sum();
        let normalization_factor = compute_normalization_factor(abs_sum, &octaves);
        let amplitudes: Vec<f64> = if def.amplitudes.is_empty() {
            alloc::vec![1.0; octave_count]
        } else {
            def.amplitudes.to_vec()
        };
        let first = create_legacy_fbm(random, def.base_octave, &amplitudes);
        let second = create_legacy_fbm(random, def.base_octave, &amplitudes);
        let value_factor = (normalization_factor * def.base_amplitude) as f32;
        let stack = NoiseStack::builder()
            .add_stack(&first, 1.0, value_factor)
            .add_stack(&second, INPUT_FACTOR, value_factor)
            .build();
        Self { stack }
    }

    pub(crate) fn get(&self, x: f64, y: f64, z: f64) -> f32 {
        self.stack.get(x, y, z)
    }

    /// `NormalNoise.createParity(firstOctave, amplitudes)` then `.create(random)`.
    pub(crate) fn create_parity(
        first_octave: i32,
        amplitudes: &[f64],
        random: &mut PositionalRandom,
    ) -> Self {
        let octave_count = amplitudes.len();
        let mut octaves: Vec<OctaveInfo> = Vec::with_capacity(octave_count);
        let mut frequency = libm::pow(2.0, first_octave as f64);
        let mut amplitude = 1.0f64
            * (libm::pow(0.5, -((octave_count as f64) - 1.0))
                / (libm::pow(0.5, -(octave_count as f64)) - 1.0));
        for i in 0..octave_count {
            let modifier = get_amplitude_modifier(amplitudes, i);
            if modifier != 0.0 {
                octaves.push(OctaveInfo {
                    octave_index: first_octave + i as i32,
                    frequency,
                    amplitude: amplitude * modifier,
                });
            }
            frequency *= 2.0;
            amplitude *= 0.5;
        }
        let target_amplitude: f64 = octaves.iter().map(|o| o.abs_amplitude()).sum();
        let new_norm = compute_normalization_factor(target_amplitude, &octaves);
        let base_amplitude = if new_norm == 0.0 {
            1.0
        } else {
            let old_norm = compute_parity_normalization_factor(1.0, octave_count, amplitudes);
            old_norm / new_norm
        };
        // Builder only records amplitude modifiers when one differs from 1.0.
        let has_modifiers = amplitudes.iter().any(|&a| a != 1.0);
        let modifiers_static: &'static [f64] = if has_modifiers {
            alloc::boxed::Box::leak(amplitudes.to_vec().into_boxed_slice())
        } else {
            &[]
        };
        let def = NoiseDef {
            name: "parity",
            base_amplitude,
            base_octave: first_octave,
            octave_count: octave_count as u32,
            normalize: true,
            legacy_normalize: false,
            amplitudes: modifiers_static,
        };
        Self::create(&def, random)
    }

    pub(crate) fn debug_layers(&self) -> alloc::vec::Vec<(f64, f32, f64, f64, f64, [u8; 16])> {
        self.stack
            .layers
            .iter()
            .map(|l| match &l.noise {
                LayerNoise::Perlin(p) => (
                    l.frequency,
                    l.amplitude,
                    p.base.offset_x,
                    p.base.offset_y,
                    p.base.offset_z,
                    p.base.perms[..16].try_into().unwrap(),
                ),
                _ => (l.frequency, l.amplitude, 0.0, 0.0, 0.0, [0u8; 16]),
            })
            .collect()
    }

    pub(crate) fn add_to_volume_point(
        &self,
        block_x: i32,
        block_y: i32,
        block_z: i32,
        xz_scale: f64,
        y_scale: f64,
        amplitude: f32,
    ) -> f32 {
        self.stack
            .add_to_volume_point(block_x, block_y, block_z, xz_scale, y_scale, amplitude)
    }
}

/// `LegacyFbmInitializer.createForLegacyNetherBiome`.
fn create_legacy_fbm(
    random: &mut dyn RandomSource,
    first_octave: i32,
    amplitudes: &[f64],
) -> NoiseStack {
    let octaves = amplitudes.len() as i32;
    let zero_octave_index = -first_octave;
    let mut noise_levels: Vec<Option<PerlinNoise>> = (0..octaves).map(|_| None).collect();
    let zero_octave = PerlinNoise::new(random);
    if zero_octave_index >= 0 && zero_octave_index < octaves {
        let zero_octave_amplitude = amplitudes[zero_octave_index as usize];
        if zero_octave_amplitude != 0.0 {
            noise_levels[zero_octave_index as usize] = Some(zero_octave);
        }
    }
    let mut i = zero_octave_index - 1;
    while i >= 0 {
        if i < octaves {
            let amplitude = amplitudes[i as usize];
            if amplitude != 0.0 {
                noise_levels[i as usize] = Some(PerlinNoise::new(random));
            } else {
                random.consume_count(262);
            }
        } else {
            random.consume_count(262);
        }
        i -= 1;
    }
    let mut factor = libm::pow(2.0, -zero_octave_index as f64);
    let mut value_factor =
        libm::pow(2.0, (octaves - 1) as f64) / (libm::pow(2.0, octaves as f64) - 1.0);
    let mut builder = NoiseStack::builder();
    for (ix, level) in noise_levels.into_iter().enumerate() {
        if let Some(noise) = level {
            builder = builder.add_perlin(noise, factor, (value_factor * amplitudes[ix]) as f32);
        }
        factor *= 2.0;
        value_factor /= 2.0;
    }
    builder.build()
}

/// `BlendedNoise` sampler, initialized from the world seed.
#[derive(Clone)]
pub struct BlendedNoiseSampler {
    min_limit_noise: NoiseStack,
    max_limit_noise: NoiseStack,
    main_noise: NoiseStack,
    xz_multiplier: f64,
    y_multiplier: f64,
    xz_factor: f64,
    y_factor: f64,
}

impl BlendedNoiseSampler {
    pub(crate) fn new(cube: &CubeNoiseConfig, random: &mut dyn RandomSource) -> Self {
        let xz_multiplier = 684.412 * cube.xz_scale;
        let y_multiplier = 684.412 * cube.y_scale;
        let limit_smear_scale_y = y_multiplier * cube.smear_scale_multiplier;
        let main_smear_scale_y = limit_smear_scale_y / cube.y_factor;
        let limit_factor = 0.99998474f32 as f64;
        let min_limit_noise = create_fbm(random, -15, limit_smear_scale_y, limit_factor);
        let max_limit_noise = create_fbm(random, -15, limit_smear_scale_y, limit_factor);
        let main_noise = create_fbm(random, -7, main_smear_scale_y, 12.75);
        Self {
            min_limit_noise,
            max_limit_noise,
            main_noise,
            xz_multiplier,
            y_multiplier,
            xz_factor: cube.xz_factor,
            y_factor: cube.y_factor,
        }
    }

    pub(crate) fn get(&self, block_x: i32, block_y: i32, block_z: i32) -> f32 {
        let main_scale_xz = self.xz_multiplier / self.xz_factor;
        let main_scale_y = self.y_multiplier / self.y_factor;
        let main_value = self.main_noise.get(
            block_x as f64 * main_scale_xz,
            block_y as f64 * main_scale_y,
            block_z as f64 * main_scale_xz,
        );
        let alpha = crate::math::clamp_f32(main_value + 0.5, 0.0, 1.0);
        if alpha == 0.0 {
            self.min_limit_noise.get(
                block_x as f64 * self.xz_multiplier,
                block_y as f64 * self.y_multiplier,
                block_z as f64 * self.xz_multiplier,
            )
        } else if alpha == 1.0 {
            self.max_limit_noise.get(
                block_x as f64 * self.xz_multiplier,
                block_y as f64 * self.y_multiplier,
                block_z as f64 * self.xz_multiplier,
            )
        } else {
            let first = self.min_limit_noise.get(
                block_x as f64 * self.xz_multiplier,
                block_y as f64 * self.y_multiplier,
                block_z as f64 * self.xz_multiplier,
            );
            let second = self.max_limit_noise.get(
                block_x as f64 * self.xz_multiplier,
                block_y as f64 * self.y_multiplier,
                block_z as f64 * self.xz_multiplier,
            );
            crate::math::lerp_f32(alpha, first, second)
        }
    }

    pub(crate) fn sample_volume_point(&self, block_x: i32, block_y: i32, block_z: i32) -> f32 {
        let main_scale_xz = self.xz_multiplier / self.xz_factor;
        let main_scale_y = self.y_multiplier / self.y_factor;
        let main_value = self.main_noise.add_to_volume_point(
            block_x,
            block_y,
            block_z,
            main_scale_xz,
            main_scale_y,
            1.0,
        );
        let alpha = crate::math::clamp_f32(main_value + 0.5, 0.0, 1.0);
        if alpha == 0.0 {
            self.min_limit_noise.add_to_volume_point(
                block_x,
                block_y,
                block_z,
                self.xz_multiplier,
                self.y_multiplier,
                1.0,
            )
        } else if alpha == 1.0 {
            self.max_limit_noise.add_to_volume_point(
                block_x,
                block_y,
                block_z,
                self.xz_multiplier,
                self.y_multiplier,
                1.0,
            )
        } else {
            let first = self.min_limit_noise.add_to_volume_point(
                block_x,
                block_y,
                block_z,
                self.xz_multiplier,
                self.y_multiplier,
                1.0,
            );
            let second = self.max_limit_noise.add_to_volume_point(
                block_x,
                block_y,
                block_z,
                self.xz_multiplier,
                self.y_multiplier,
                1.0,
            );
            crate::math::lerp_f32(alpha, first, second)
        }
    }
}

#[derive(Clone, Copy)]
pub struct CubeNoiseConfig {
    pub(crate) xz_scale: f64,
    pub(crate) y_scale: f64,
    pub(crate) xz_factor: f64,
    pub(crate) y_factor: f64,
    pub(crate) smear_scale_multiplier: f64,
}

fn create_fbm(
    random: &mut dyn RandomSource,
    first_octave: i32,
    smear_scale_y: f64,
    mut value_factor: f64,
) -> NoiseStack {
    let octaves = -first_octave + 1;
    let mut factor = 1.0f64;
    value_factor /= libm::pow(2.0, octaves as f64) - 1.0;
    let mut layers: Vec<Layer> = Vec::new();
    for _i in (0..octaves).rev() {
        let layer_noise = SmearedPerlinNoise::new(random, smear_scale_y * factor);
        layers.push(Layer {
            noise: LayerNoise::Smeared(layer_noise),
            frequency: factor,
            amplitude: value_factor as f32,
        });
        factor /= 2.0;
        value_factor *= 2.0;
    }
    NoiseStack { layers }
}
