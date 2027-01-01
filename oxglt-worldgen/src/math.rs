//! Java-compatible arithmetic, hashing and math helpers used by vanilla worldgen.

use alloc::string::String;
use alloc::vec::Vec;

/// `Math.floor` for f64.
#[inline]
pub(crate) fn floor_f64(x: f64) -> f64 {
    libm::floor(x)
}

/// `Math.floor` for f32.
#[inline]
#[allow(dead_code)]
pub(crate) fn floor_f32(x: f32) -> f32 {
    libm::floorf(x)
}

/// `(int) Math.floor(v)`.
#[inline]
#[allow(dead_code)]
pub(crate) fn floor_i32(v: f64) -> i32 {
    libm::floor(v) as i32
}

/// `Mth.floor(float)`.
#[inline]
pub(crate) fn mth_floor_f32(v: f32) -> i32 {
    libm::floorf(v) as i32
}

/// `Mth.floor(double)`.
#[inline]
pub(crate) fn mth_floor_f64(v: f64) -> i32 {
    libm::floor(v) as i32
}

/// `Math.floorDiv(int, int)` (Java rounds toward negative infinity).
#[inline]
pub(crate) fn floor_div_i32(a: i32, b: i32) -> i32 {
    let q = a / b;
    let r = a % b;
    if r != 0 && ((r < 0) != (b < 0)) {
        q - 1
    } else {
        q
    }
}

/// `Math.floorMod(int, int)`.
#[inline]
pub(crate) fn floor_mod_i32(a: i32, b: i32) -> i32 {
    let r = a % b;
    if r != 0 && ((r < 0) != (b < 0)) {
        r + b
    } else {
        r
    }
}

/// Java `Math.min(float, float)` including NaN and signed-zero semantics.
#[inline]
pub(crate) fn java_min_f32(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        f32::NAN
    } else if a == 0.0 && b == 0.0 && (a.is_sign_negative() || b.is_sign_negative()) {
        -0.0
    } else if a <= b {
        a
    } else {
        b
    }
}

/// Java `Math.max(float, float)` including NaN and signed-zero semantics.
#[inline]
pub(crate) fn java_max_f32(a: f32, b: f32) -> f32 {
    if a.is_nan() || b.is_nan() {
        f32::NAN
    } else if a == 0.0 && b == 0.0 && (a.is_sign_positive() || b.is_sign_positive()) {
        0.0
    } else if a >= b {
        a
    } else {
        b
    }
}

/// Java `Math.min(double, double)`.
#[inline]
#[allow(dead_code)]
pub(crate) fn java_min_f64(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == 0.0 && b == 0.0 && (a.is_sign_negative() || b.is_sign_negative()) {
        -0.0
    } else if a <= b {
        a
    } else {
        b
    }
}

/// Java `Math.max(double, double)`.
#[inline]
#[allow(dead_code)]
pub(crate) fn java_max_f64(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        f64::NAN
    } else if a == 0.0 && b == 0.0 && (a.is_sign_positive() || b.is_sign_positive()) {
        0.0
    } else if a >= b {
        a
    } else {
        b
    }
}

/// `Math.clamp(long, int, int)` style clamp.
#[inline]
pub(crate) fn clamp_i32(v: i32, min: i32, max: i32) -> i32 {
    if v < min {
        min
    } else if v > max {
        max
    } else {
        v
    }
}

/// Java `Math.clamp(float)`.
#[inline]
pub(crate) fn clamp_f32(v: f32, min: f32, max: f32) -> f32 {
    if v < min {
        min
    } else if v > max {
        max
    } else {
        v
    }
}

/// Java `Math.clamp(double)`.
#[inline]
pub(crate) fn clamp_f64(v: f64, min: f64, max: f64) -> f64 {
    if v < min {
        min
    } else if v > max {
        max
    } else {
        v
    }
}

/// `Mth.lerp(float, float, float)`.
#[inline]
pub(crate) fn lerp_f32(alpha: f32, p0: f32, p1: f32) -> f32 {
    p0 + alpha * (p1 - p0)
}

/// `Mth.lerp(double, double, double)`.
#[inline]
pub(crate) fn lerp_f64(alpha: f64, p0: f64, p1: f64) -> f64 {
    p0 + alpha * (p1 - p0)
}

/// `Mth.lerp2(float, float, float, float, float, float)`.
#[inline]
fn lerp2_f32(alpha1: f32, alpha2: f32, x00: f32, x10: f32, x01: f32, x11: f32) -> f32 {
    lerp_f32(
        alpha2,
        lerp_f32(alpha1, x00, x10),
        lerp_f32(alpha1, x01, x11),
    )
}

/// `Mth.lerp3` for f32.
#[allow(clippy::too_many_arguments)]
#[inline]
pub(crate) fn lerp3_f32(
    alpha1: f32,
    alpha2: f32,
    alpha3: f32,
    x000: f32,
    x100: f32,
    x010: f32,
    x110: f32,
    x001: f32,
    x101: f32,
    x011: f32,
    x111: f32,
) -> f32 {
    lerp_f32(
        alpha3,
        lerp2_f32(alpha1, alpha2, x000, x100, x010, x110),
        lerp2_f32(alpha1, alpha2, x001, x101, x011, x111),
    )
}

/// `Mth.smoothstep(float)`.
#[inline]
pub(crate) fn smoothstep(x: f32) -> f32 {
    x * x * x * (x * (x * 6.0 - 15.0) + 10.0)
}

/// `Mth.square(float)`.
#[inline]
pub(crate) fn square_f32(x: f32) -> f32 {
    x * x
}

/// `Mth.cube(float)`.
#[inline]
#[allow(dead_code)]
pub(crate) fn cube_f32(x: f32) -> f32 {
    x * x * x
}

/// `Mth.square(double)`.
#[inline]
pub(crate) fn square_f64(x: f64) -> f64 {
    x * x
}

/// `Mth.square(long)` with Java wrapping overflow.
#[inline]
#[allow(dead_code)]
pub(crate) fn square_i64(x: i64) -> i64 {
    x.wrapping_mul(x)
}

/// `Mth.square(int)` with Java wrapping overflow.
#[inline]
#[allow(dead_code)]
pub(crate) fn square_i32(x: i32) -> i32 {
    x.wrapping_mul(x)
}

/// `Mth.lengthSquared(float, float, float)`.
#[inline]
pub(crate) fn length_squared_f32(x: f32, y: f32, z: f32) -> f32 {
    x * x + y * y + z * z
}

/// `Mth.lengthSquared(double, double, double)`.
#[inline]
#[allow(dead_code)]
pub(crate) fn length_squared_f64(x: f64, y: f64, z: f64) -> f64 {
    x * x + y * y + z * z
}

/// `Mth.length(float, float, float)`.
#[inline]
#[allow(dead_code)]
pub(crate) fn length_f32(x: f32, y: f32, z: f32) -> f32 {
    libm::sqrtf(length_squared_f32(x, y, z))
}

/// `Mth.sqrt(float)`.
#[inline]
pub(crate) fn sqrt_f32(x: f32) -> f32 {
    libm::sqrtf(x)
}

/// `Mth.sqrt(double)` via libm.
#[inline]
#[allow(dead_code)]
pub(crate) fn sqrt_f64(x: f64) -> f64 {
    libm::sqrt(x)
}

/// `Mth.invSqrt(double)` (JOML `1.0 / Math.sqrt(x)`).
#[inline]
pub(crate) fn inv_sqrt_f64(x: f64) -> f64 {
    1.0 / libm::sqrt(x)
}

/// `Mth.fastInvSqrt(double)` (bit-trick inverse square root).
#[inline]
pub(crate) fn fast_inv_sqrt_f64(x: f64) -> f64 {
    let xhalf = 0.5 * x;
    let i = x.to_bits() as i64;
    let i = 6910469410427058090i64.wrapping_sub(i >> 1);
    let y = f64::from_bits(i as u64);
    y * (1.5 - xhalf * y * y)
}

/// `Mth.inverseLerp(double, double, double)`.
#[inline]
fn inverse_lerp_f64(value: f64, min: f64, max: f64) -> f64 {
    (value - min) / (max - min)
}

/// `Mth.inverseLerp(float, float, float)`.
#[inline]
pub(crate) fn inverse_lerp_f32(value: f32, min: f32, max: f32) -> f32 {
    (value - min) / (max - min)
}

/// `Mth.clampedLerp(double, double, double)`.
#[inline]
fn clamped_lerp_f64(factor: f64, min: f64, max: f64) -> f64 {
    if factor < 0.0 {
        min
    } else if factor > 1.0 {
        max
    } else {
        lerp_f64(factor, min, max)
    }
}

/// `Mth.clampedLerp(float, float, float)`.
#[inline]
pub(crate) fn clamped_lerp_f32(factor: f32, min: f32, max: f32) -> f32 {
    if factor < 0.0 {
        min
    } else if factor > 1.0 {
        max
    } else {
        lerp_f32(factor, min, max)
    }
}

/// `Mth.clampedMap(double, ...)`.
#[inline]
pub(crate) fn clamped_map_f64(
    value: f64,
    from_min: f64,
    from_max: f64,
    to_min: f64,
    to_max: f64,
) -> f64 {
    clamped_lerp_f64(inverse_lerp_f64(value, from_min, from_max), to_min, to_max)
}

/// `Mth.clampedMap(float, ...)`.
#[inline]
pub(crate) fn clamped_map_f32(
    value: f32,
    from_min: f32,
    from_max: f32,
    to_min: f32,
    to_max: f32,
) -> f32 {
    clamped_lerp_f32(inverse_lerp_f32(value, from_min, from_max), to_min, to_max)
}

/// `Mth.map(double, ...)`.
#[inline]
pub(crate) fn map_f64(value: f64, from_min: f64, from_max: f64, to_min: f64, to_max: f64) -> f64 {
    lerp_f64(inverse_lerp_f64(value, from_min, from_max), to_min, to_max)
}

/// `Mth.map(float, ...)`.
#[inline]
#[allow(dead_code)]
pub(crate) fn map_f32(value: f32, from_min: f32, from_max: f32, to_min: f32, to_max: f32) -> f32 {
    lerp_f32(inverse_lerp_f32(value, from_min, from_max), to_min, to_max)
}

/// `Mth.quantize(double, int)`.
#[inline]
pub(crate) fn quantize_f64(value: f64, resolution: i32) -> i32 {
    (libm::floor(value / resolution as f64) as i32) * resolution
}

/// `Mth.randomBetween(RandomSource, float, float)`.
#[inline]
pub(crate) fn random_between_f32(next_float: f32, min: f32, max_exclusive: f32) -> f32 {
    next_float * (max_exclusive - min) + min
}

/// `Mth.getSeed(int, int, int)` with Java int/long overflow semantics.
#[inline]
pub(crate) fn get_seed(x: i32, y: i32, z: i32) -> i64 {
    let x_part = x.wrapping_mul(3129871) as i64;
    let z_part = (z as i64).wrapping_mul(116129781);
    let mut seed = x_part ^ z_part ^ (y as i64);
    seed = seed
        .wrapping_mul(seed)
        .wrapping_mul(42317861)
        .wrapping_add(seed.wrapping_mul(11));
    seed >> 16
}

/// Guava `Longs.fromBytes` style big-endian long from 8 bytes.
#[inline]
fn be_i64(b: &[u8]) -> i64 {
    i64::from_be_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
}

/// `RandomSupport.mixStafford13(long)`.
#[inline]
fn mix_stafford13(mut z: i64) -> i64 {
    let u = z as u64;
    let u = (u ^ (u >> 30)).wrapping_mul(-4658895280553007687i64 as u64);
    let u = (u ^ (u >> 27)).wrapping_mul(-7723592293110705685i64 as u64);
    z = (u ^ (u >> 31)) as i64;
    z
}

/// `Mth.sin(double)` using Minecraft's 65536-entry lookup table.
pub(crate) fn mth_sin(i: f64) -> f32 {
    const SIN_BYTES: &[u8] = include_bytes!("../data/mth_sin.bin");
    let idx = if i >= 0.0 {
        ((i * 10430.378350470453 + 0.5) as i64 & 65535) as usize
    } else {
        ((-i * 10430.378350470453 + 0.5) as i64 & 65535) as usize
    };
    let v = f32::from_le_bytes([
        SIN_BYTES[idx * 4],
        SIN_BYTES[idx * 4 + 1],
        SIN_BYTES[idx * 4 + 2],
        SIN_BYTES[idx * 4 + 3],
    ]);
    if i >= 0.0 {
        v
    } else {
        -v
    }
}

/// `Mth.cos(double)` using Minecraft's 65536-entry lookup table.
pub(crate) fn mth_cos(i: f64) -> f32 {
    const SIN_BYTES: &[u8] = include_bytes!("../data/mth_sin.bin");
    let idx = if i >= 0.0 {
        ((i * 10430.378350470453 + 16384.0 + 0.5) as i64 & 65535) as usize
    } else {
        ((-i * 10430.378350470453 + 16384.0 + 0.5) as i64 & 65535) as usize
    };
    f32::from_le_bytes([
        SIN_BYTES[idx * 4],
        SIN_BYTES[idx * 4 + 1],
        SIN_BYTES[idx * 4 + 2],
        SIN_BYTES[idx * 4 + 3],
    ])
}

/// `Mth.cos(float)` promoted to double then table lookup.
#[inline]
pub(crate) fn mth_cos_f32(i: f32) -> f32 {
    mth_cos(i as f64)
}

/// `Mth.sin(float)` promoted to double then table lookup.
#[inline]
pub(crate) fn mth_sin_f32(i: f32) -> f32 {
    mth_sin(i as f64)
}

/// `Mth.sqrt` and `Mth.cube` helpers combined into Java float bit operations.
#[inline]
#[allow(dead_code)]
pub(crate) fn java_int_div(a: i32, b: i32) -> i32 {
    a / b
}

/// Java `Integer.remainderUnsigned`.
#[inline]
fn remainder_unsigned(a: i32, b: i32) -> i32 {
    ((a as u32) % (b as u32)) as i32
}

// ---------------------------------------------------------------------------
// Java-compatible random sources
// ---------------------------------------------------------------------------

pub trait RandomSource {
    fn count(&self) -> u64 {
        0
    }
    fn next_int(&mut self) -> i32;
    fn next_int_bound(&mut self, bound: i32) -> i32;
    fn next_long(&mut self) -> i64;
    fn next_bool(&mut self) -> bool;
    fn next_float(&mut self) -> f32;
    fn next_double(&mut self) -> f64;
    fn consume_count(&mut self, rounds: i32);
    fn next_gaussian(&mut self) -> f64 {
        loop {
            let v1 = 2.0 * self.next_double() - 1.0;
            let v2 = 2.0 * self.next_double() - 1.0;
            let s = v1 * v1 + v2 * v2;
            if s < 1.0 && s != 0.0 {
                return v1 * libm::sqrt(-2.0 * libm::log(s) / s);
            }
        }
    }
}

/// `LegacyRandomSource` / `SingleThreadedRandomSource` (48-bit LCG).
#[derive(Clone)]
pub struct LegacyRandom {
    seed: i64,
    have_next_gaussian: bool,
    next_next_gaussian: f64,
}

#[allow(dead_code)]
impl LegacyRandom {
    pub(crate) fn new(seed: i64) -> Self {
        let mut r = Self {
            seed: 0,
            have_next_gaussian: false,
            next_next_gaussian: 0.0,
        };
        r.set_seed(seed);
        r
    }

    pub(crate) fn set_seed(&mut self, seed: i64) {
        self.seed = (seed ^ 25214903917) & 281474976710655;
        self.have_next_gaussian = false;
    }

    #[inline]
    fn next_bits(&mut self, bits: u32) -> i32 {
        self.seed = self.seed.wrapping_mul(25214903917).wrapping_add(11) & 281474976710655;
        (self.seed >> (48 - bits)) as i32
    }

    pub(crate) fn fork(&mut self) -> Self {
        Self::new(self.next_long())
    }

    pub(crate) fn fork_positional(&mut self) -> PositionalRandomFactory {
        PositionalRandomFactory::Legacy {
            seed: self.next_long(),
        }
    }

    /// `WorldgenRandom.setLargeFeatureSeed` over a legacy source.
    pub(crate) fn set_large_feature_seed(&mut self, seed: i64, chunk_x: i32, chunk_z: i32) {
        self.set_seed(seed);
        let x_scale = RandomSource::next_long(self);
        let z_scale = RandomSource::next_long(self);
        let result =
            (chunk_x as i64).wrapping_mul(x_scale) ^ (chunk_z as i64).wrapping_mul(z_scale) ^ seed;
        self.set_seed(result);
    }

    /// `WorldgenRandom.setLargeFeatureWithSalt` over a legacy source.
    pub(crate) fn set_large_feature_with_salt(&mut self, seed: i64, x: i32, z: i32, salt: i32) {
        let result = (x as i64)
            .wrapping_mul(341873128712)
            .wrapping_add((z as i64).wrapping_mul(132897987541))
            .wrapping_add(seed)
            .wrapping_add(salt as i64);
        self.set_seed(result);
    }
}

impl RandomSource for LegacyRandom {
    fn next_int(&mut self) -> i32 {
        self.next_bits(32)
    }

    fn next_int_bound(&mut self, bound: i32) -> i32 {
        if bound <= 0 {
            panic!("Bound must be positive");
        }
        if bound & (bound.wrapping_sub(1)) == 0 {
            return (((bound as i64) * (self.next_bits(31) as i64)) >> 31) as i32;
        }
        loop {
            let sample = self.next_bits(31);
            let modulo = sample % bound;
            if sample - modulo + (bound - 1) >= 0 {
                return modulo;
            }
        }
    }

    fn next_long(&mut self) -> i64 {
        let upper = self.next_bits(32);
        let lower = self.next_bits(32);
        ((upper as i64) << 32).wrapping_add(lower as i64)
    }

    fn next_bool(&mut self) -> bool {
        self.next_bits(1) != 0
    }

    fn next_float(&mut self) -> f32 {
        self.next_bits(24) as f32 * 5.9604645e-8f32
    }

    fn next_double(&mut self) -> f64 {
        let upper = self.next_bits(26) as i64;
        let lower = self.next_bits(27) as i64;
        let combined = (upper << 27).wrapping_add(lower);
        (combined as f64) * 1.1102230246251565e-16
    }

    fn next_gaussian(&mut self) -> f64 {
        if self.have_next_gaussian {
            self.have_next_gaussian = false;
            return self.next_next_gaussian;
        }
        let (x, y, s) = loop {
            let x = 2.0 * self.next_double() - 1.0;
            let y = 2.0 * self.next_double() - 1.0;
            let s = x * x + y * y;
            if s < 1.0 && s != 0.0 {
                break (x, y, s);
            }
        };
        let multiplier = libm::sqrt(-2.0 * libm::log(s) / s);
        self.next_next_gaussian = y * multiplier;
        self.have_next_gaussian = true;
        x * multiplier
    }

    fn consume_count(&mut self, rounds: i32) {
        for _ in 0..rounds {
            self.next_int();
        }
    }
}

/// `Xoroshiro128PlusPlus`.
#[derive(Clone, Copy)]
pub struct Xoroshiro128PlusPlus {
    seed_lo: i64,
    seed_hi: i64,
}

impl Xoroshiro128PlusPlus {
    fn new(seed_lo: i64, seed_hi: i64) -> Self {
        if (seed_lo | seed_hi) == 0 {
            Self {
                seed_lo: -7046029254386353131,
                seed_hi: 7640891576956012809,
            }
        } else {
            Self { seed_lo, seed_hi }
        }
    }

    #[inline]
    fn next_long(&mut self) -> i64 {
        let s0 = self.seed_lo;
        let s1 = self.seed_hi;
        let result = (s0.wrapping_add(s1)).rotate_left(17).wrapping_add(s0);
        let s1x = s1 ^ s0;
        self.seed_lo = s0.rotate_left(49) ^ s1x ^ (s1x << 21);
        self.seed_hi = s1x.rotate_left(28);
        result
    }
}

/// `XoroshiroRandomSource`.
#[derive(Clone)]
pub struct XoroshiroRandom {
    rng: Xoroshiro128PlusPlus,
    have_next_gaussian: bool,
    next_next_gaussian: f64,
}

#[allow(dead_code)]
impl XoroshiroRandom {
    pub(crate) fn new(seed: i64) -> Self {
        let (lo, hi) = upgrade_seed_to_128bit(seed);
        Self {
            rng: Xoroshiro128PlusPlus::new(lo, hi),
            have_next_gaussian: false,
            next_next_gaussian: 0.0,
        }
    }

    fn from_raw(lo: i64, hi: i64) -> Self {
        Self {
            rng: Xoroshiro128PlusPlus::new(lo, hi),
            have_next_gaussian: false,
            next_next_gaussian: 0.0,
        }
    }

    fn next_bits(&mut self, bits: u32) -> u64 {
        (self.rng.next_long() as u64) >> (64 - bits)
    }

    pub(crate) fn fork(&mut self) -> Self {
        let lo = self.rng.next_long();
        let hi = self.rng.next_long();
        Self::from_raw(lo, hi)
    }

    pub(crate) fn fork_positional(&mut self) -> PositionalRandomFactory {
        let lo = self.rng.next_long();
        let hi = self.rng.next_long();
        PositionalRandomFactory::Xoroshiro {
            seed_lo: lo,
            seed_hi: hi,
        }
    }
}

impl RandomSource for XoroshiroRandom {
    fn next_int(&mut self) -> i32 {
        self.rng.next_long() as i32
    }

    fn next_int_bound(&mut self, bound: i32) -> i32 {
        if bound <= 0 {
            panic!("Bound must be positive");
        }
        let mut random_bits = (self.next_int() as u32) as u64;
        let mut multiplied = random_bits * (bound as u32 as u64);
        let mut fractional = multiplied & 0xFFFF_FFFF;
        if fractional < bound as u64 {
            let unbiased = remainder_unsigned((!bound).wrapping_add(1), bound) as u64;
            while fractional < unbiased {
                random_bits = (self.next_int() as u32) as u64;
                multiplied = random_bits * (bound as u32 as u64);
                fractional = multiplied & 0xFFFF_FFFF;
            }
        }
        (multiplied >> 32) as i32
    }

    fn next_long(&mut self) -> i64 {
        self.rng.next_long()
    }

    fn next_bool(&mut self) -> bool {
        (self.rng.next_long() & 1) != 0
    }

    fn next_float(&mut self) -> f32 {
        self.next_bits(24) as f32 * 5.9604645e-8f32
    }

    fn next_double(&mut self) -> f64 {
        (self.next_bits(53) as f64) * 1.1102230246251565e-16
    }

    fn next_gaussian(&mut self) -> f64 {
        if self.have_next_gaussian {
            self.have_next_gaussian = false;
            return self.next_next_gaussian;
        }
        let (x, y, s) = loop {
            let x = 2.0 * self.next_double() - 1.0;
            let y = 2.0 * self.next_double() - 1.0;
            let s = x * x + y * y;
            if s < 1.0 && s != 0.0 {
                break (x, y, s);
            }
        };
        let multiplier = libm::sqrt(-2.0 * libm::log(s) / s);
        self.next_next_gaussian = y * multiplier;
        self.have_next_gaussian = true;
        x * multiplier
    }

    fn consume_count(&mut self, rounds: i32) {
        for _ in 0..rounds {
            self.rng.next_long();
        }
    }
}

/// `WorldgenRandom` wrapper used by carvers/features. It extends the legacy
/// bitwise random methods but can wrap either a legacy or xoroshiro source.
pub struct WorldgenRandom {
    source: WorldgenRandomSource,
    have_next_gaussian: bool,
    next_next_gaussian: f64,
    count: u64,
}

pub enum WorldgenRandomSource {
    Legacy(LegacyRandom),
    Xoroshiro(XoroshiroRandom),
}

#[allow(dead_code)]
impl WorldgenRandom {
    pub(crate) fn new(random: LegacyRandom) -> Self {
        Self {
            source: WorldgenRandomSource::Legacy(random),
            have_next_gaussian: false,
            next_next_gaussian: 0.0,
            count: 0,
        }
    }

    pub(crate) fn with_xoroshiro(seed: i64) -> Self {
        Self {
            source: WorldgenRandomSource::Xoroshiro(XoroshiroRandom::new(seed)),
            have_next_gaussian: false,
            next_next_gaussian: 0.0,
            count: 0,
        }
    }

    #[inline]
    fn next_bits(&mut self, bits: u32) -> i32 {
        self.count += 1;
        match &mut self.source {
            WorldgenRandomSource::Legacy(r) => r.next_bits(bits),
            WorldgenRandomSource::Xoroshiro(r) => (r.rng.next_long() as u64 >> (64 - bits)) as i32,
        }
    }

    fn set_seed(&mut self, seed: i64) {
        match &mut self.source {
            WorldgenRandomSource::Legacy(r) => r.set_seed(seed),
            WorldgenRandomSource::Xoroshiro(r) => {
                let (lo, hi) = upgrade_seed_to_128bit(seed);
                r.rng = Xoroshiro128PlusPlus::new(lo, hi);
            }
        }
    }

    fn next_long(&mut self) -> i64 {
        let upper = self.next_bits(32);
        let lower = self.next_bits(32);
        ((upper as i64) << 32).wrapping_add(lower as i64)
    }

    pub(crate) fn next_int_bound(&mut self, bound: i32) -> i32 {
        if bound <= 0 {
            panic!("Bound must be positive");
        }
        if bound & (bound.wrapping_sub(1)) == 0 {
            return (((bound as i64) * (self.next_bits(31) as i64)) >> 31) as i32;
        }
        loop {
            let sample = self.next_bits(31);
            let modulo = sample % bound;
            if sample - modulo + (bound - 1) >= 0 {
                return modulo;
            }
        }
    }

    pub(crate) fn next_float(&mut self) -> f32 {
        self.next_bits(24) as f32 * 5.9604645e-8f32
    }

    pub(crate) fn next_double(&mut self) -> f64 {
        let upper = self.next_bits(26) as i64;
        let lower = self.next_bits(27) as i64;
        let combined = (upper << 27).wrapping_add(lower);
        (combined as f64) * 1.1102230246251565e-16
    }

    pub(crate) fn next_bool(&mut self) -> bool {
        self.next_bits(1) != 0
    }

    pub(crate) fn consume_count(&mut self, rounds: i32) {
        for _ in 0..rounds {
            self.next_bits(32);
        }
    }

    pub(crate) fn set_large_feature_seed(&mut self, seed: i64, chunk_x: i32, chunk_z: i32) {
        self.set_seed(seed);
        let x_scale = self.next_long();
        let z_scale = self.next_long();
        let result =
            (chunk_x as i64).wrapping_mul(x_scale) ^ (chunk_z as i64).wrapping_mul(z_scale) ^ seed;
        self.set_seed(result);
    }

    pub(crate) fn set_feature_seed(&mut self, seed: i64, index: i32, step: i32) {
        let result = seed
            .wrapping_add(index as i64)
            .wrapping_add(10000i64.wrapping_mul(step as i64));
        self.set_seed(result);
    }

    pub(crate) fn set_decoration_seed(&mut self, seed: i64, chunk_x: i32, chunk_z: i32) -> i64 {
        self.set_seed(seed);
        let x_scale = self.next_long() | 1;
        let z_scale = self.next_long() | 1;
        let result = (chunk_x as i64)
            .wrapping_mul(x_scale)
            .wrapping_add((chunk_z as i64).wrapping_mul(z_scale))
            ^ seed;
        self.set_seed(result);
        result
    }
}

impl RandomSource for WorldgenRandom {
    fn count(&self) -> u64 {
        self.count
    }
    fn next_int(&mut self) -> i32 {
        self.next_bits(32)
    }
    fn next_int_bound(&mut self, bound: i32) -> i32 {
        WorldgenRandom::next_int_bound(self, bound)
    }
    fn next_long(&mut self) -> i64 {
        WorldgenRandom::next_long(self)
    }
    fn next_bool(&mut self) -> bool {
        self.next_bits(1) != 0
    }
    fn next_float(&mut self) -> f32 {
        self.next_bits(24) as f32 * 5.9604645e-8f32
    }
    fn next_double(&mut self) -> f64 {
        let upper = self.next_bits(26) as i64;
        let lower = self.next_bits(27) as i64;
        let combined = (upper << 27).wrapping_add(lower);
        (combined as f64) * 1.1102230246251565e-16
    }
    fn next_gaussian(&mut self) -> f64 {
        if self.have_next_gaussian {
            self.have_next_gaussian = false;
            return self.next_next_gaussian;
        }
        let (x, y, s) = loop {
            let x = 2.0 * self.next_double() - 1.0;
            let y = 2.0 * self.next_double() - 1.0;
            let s = x * x + y * y;
            if s < 1.0 && s != 0.0 {
                break (x, y, s);
            }
        };
        let multiplier = libm::sqrt(-2.0 * libm::log(s) / s);
        self.next_next_gaussian = y * multiplier;
        self.have_next_gaussian = true;
        x * multiplier
    }
    fn consume_count(&mut self, rounds: i32) {
        for _ in 0..rounds {
            self.next_bits(32);
        }
    }
}

/// `RandomSupport.upgradeSeedTo128bit`.
fn upgrade_seed_to_128bit(seed: i64) -> (i64, i64) {
    let low = seed ^ 7640891576956012809;
    let high = low.wrapping_add(-7046029254386353131);
    (mix_stafford13(low), mix_stafford13(high))
}

/// `PositionalRandomFactory`.
#[derive(Clone, Copy)]
pub enum PositionalRandomFactory {
    Xoroshiro { seed_lo: i64, seed_hi: i64 },
    Legacy { seed: i64 },
}

#[allow(dead_code)]
impl PositionalRandomFactory {
    pub(crate) fn at(&self, x: i32, y: i32, z: i32) -> PositionalRandom {
        let positional = get_seed(x, y, z);
        match *self {
            Self::Xoroshiro { seed_lo, seed_hi } => PositionalRandom::Xoroshiro(
                XoroshiroRandom::from_raw(positional ^ seed_lo, seed_hi),
            ),
            Self::Legacy { seed } => PositionalRandom::Legacy(LegacyRandom::new(positional ^ seed)),
        }
    }

    #[allow(clippy::wrong_self_convention)]
    pub(crate) fn from_hash_of(&self, name: &str) -> PositionalRandom {
        match *self {
            Self::Xoroshiro { seed_lo, seed_hi } => {
                let (lo, hi) = seed_from_hash_of(name);
                PositionalRandom::Xoroshiro(XoroshiroRandom::from_raw(lo ^ seed_lo, hi ^ seed_hi))
            }
            Self::Legacy { seed } => {
                PositionalRandom::Legacy(LegacyRandom::new((java_string_hash(name) as i64) ^ seed))
            }
        }
    }

    #[allow(clippy::wrong_self_convention)]
    pub(crate) fn from_seed(&self, seed: i64) -> PositionalRandom {
        match *self {
            Self::Xoroshiro { seed_lo, seed_hi } => PositionalRandom::Xoroshiro(
                XoroshiroRandom::from_raw(seed ^ seed_lo, seed ^ seed_hi),
            ),
            Self::Legacy { .. } => PositionalRandom::Legacy(LegacyRandom::new(seed)),
        }
    }

    #[inline]
    #[allow(clippy::wrong_self_convention)]
    pub(crate) fn xor_positional_seed(&self, x: i32, y: i32, z: i32) -> PositionalRandom {
        self.at(x, y, z)
    }
}

pub enum PositionalRandom {
    Xoroshiro(XoroshiroRandom),
    Legacy(LegacyRandom),
}

impl PositionalRandom {
    pub(crate) fn fork_positional(&mut self) -> PositionalRandomFactory {
        match self {
            Self::Xoroshiro(r) => r.fork_positional(),
            Self::Legacy(r) => r.fork_positional(),
        }
    }
}

impl RandomSource for PositionalRandom {
    fn next_int(&mut self) -> i32 {
        match self {
            Self::Xoroshiro(r) => r.next_int(),
            Self::Legacy(r) => r.next_int(),
        }
    }
    fn next_int_bound(&mut self, bound: i32) -> i32 {
        match self {
            Self::Xoroshiro(r) => r.next_int_bound(bound),
            Self::Legacy(r) => r.next_int_bound(bound),
        }
    }
    fn next_long(&mut self) -> i64 {
        match self {
            Self::Xoroshiro(r) => r.next_long(),
            Self::Legacy(r) => r.next_long(),
        }
    }
    fn next_bool(&mut self) -> bool {
        match self {
            Self::Xoroshiro(r) => r.next_bool(),
            Self::Legacy(r) => r.next_bool(),
        }
    }
    fn next_float(&mut self) -> f32 {
        match self {
            Self::Xoroshiro(r) => r.next_float(),
            Self::Legacy(r) => r.next_float(),
        }
    }
    fn next_double(&mut self) -> f64 {
        match self {
            Self::Xoroshiro(r) => r.next_double(),
            Self::Legacy(r) => r.next_double(),
        }
    }
    fn consume_count(&mut self, rounds: i32) {
        match self {
            Self::Xoroshiro(r) => r.consume_count(rounds),
            Self::Legacy(r) => r.consume_count(rounds),
        }
    }
}

/// Java `String.hashCode()` (UTF-16 code units).
fn java_string_hash(s: &str) -> i32 {
    let mut h: i32 = 0;
    for c in s.encode_utf16() {
        h = h.wrapping_mul(31).wrapping_add(c as i32);
    }
    h
}

/// `RandomSupport.seedFromHashOf`.
fn seed_from_hash_of(input: &str) -> (i64, i64) {
    let digest = md5(input.as_bytes());
    (be_i64(&digest[0..8]), be_i64(&digest[8..16]))
}

/// `BiomeManager.obfuscateSeed(seed)`.
pub(crate) fn obfuscate_seed(seed: i64) -> i64 {
    let digest = sha256(&seed.to_le_bytes());
    i64::from_le_bytes([
        digest[0], digest[1], digest[2], digest[3], digest[4], digest[5], digest[6], digest[7],
    ])
}

/// `LinearCongruentialGenerator.next`.
#[inline]
pub(crate) fn lcg_next(mut rval: i64, c: i64) -> i64 {
    rval = rval.wrapping_mul(
        rval.wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407),
    );
    rval.wrapping_add(c)
}

// ---------------------------------------------------------------------------
// MD5 and SHA-256 (no_std, fixed allocations)
// ---------------------------------------------------------------------------

#[allow(clippy::manual_div_ceil, clippy::needless_range_loop)]
fn md5(data: &[u8]) -> [u8; 16] {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];
    let mut msg = Vec::with_capacity((data.len() + 72) & !63);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.extend_from_slice(&bit_len.to_le_bytes());

    let mut a0: u32 = 0x67452301;
    let mut b0: u32 = 0xefcdab89;
    let mut c0: u32 = 0x98badcfe;
    let mut d0: u32 = 0x10325476;
    for chunk in msg.as_chunks::<64>().0 {
        let mut m = [0u32; 16];
        for (i, w) in m.iter_mut().enumerate() {
            *w = u32::from_le_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let f = f.wrapping_add(a).wrapping_add(K[i]).wrapping_add(m[g]);
            a = d;
            d = c;
            c = b;
            b = b.wrapping_add(f.rotate_left(S[i]));
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    let mut out = [0u8; 16];
    out[0..4].copy_from_slice(&a0.to_le_bytes());
    out[4..8].copy_from_slice(&b0.to_le_bytes());
    out[8..12].copy_from_slice(&c0.to_le_bytes());
    out[12..16].copy_from_slice(&d0.to_le_bytes());
    out
}

#[allow(clippy::needless_range_loop)]
fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut msg = Vec::with_capacity((data.len() + 72) & !63);
    msg.extend_from_slice(data);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    let bit_len = (data.len() as u64).wrapping_mul(8);
    msg.extend_from_slice(&bit_len.to_be_bytes());
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    for chunk in msg.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

/// Scratch buffers used by SHA-256/MD5-free name helpers.
#[allow(dead_code)]
fn _string_scratch(s: &str) -> String {
    let mut out = String::new();
    out.push_str(s);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hashes_match_guava() {
        assert_eq!(obfuscate_seed(0), 8794265229978523055);
        assert_eq!(obfuscate_seed(1), -6467378160175308932);
        assert_eq!(obfuscate_seed(12345), 293737985876514017);
        assert_eq!(obfuscate_seed(-1), 6759447113877070610);
        assert_eq!(obfuscate_seed(i64::MAX), 7179146226492139882);
    }

    #[test]
    fn random_matches_java_smoke() {
        let mut l = LegacyRandom::new(0);
        assert_eq!(l.next_int_bound(16), 11);
        let mut l2 = LegacyRandom::new(12345);
        assert_eq!(l2.next_int(), 1553932502);
        assert_eq!(l2.next_long(), -8979699159253079774);
        assert_eq!(l2.next_float(), 0.9171147);
        assert_eq!(l2.next_double(), 0.8330913489710237);

        let mut x = XoroshiroRandom::new(12345);
        assert_eq!(x.next_long(), -8118485274630516485);
        assert_eq!(x.next_int_bound(16), 13);
        assert_eq!(x.next_float(), 0.2246334);
        assert_eq!(x.next_double(), 0.06648869277406588);

        let mut x2 = XoroshiroRandom::new(0);
        assert_eq!(x2.next_long(), 3038984756725240190);
        assert_eq!(x2.next_int_bound(16), 2);
    }
}

/// Minecraft `Direction` enum (Down, Up, North, South, West, East order).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Direction {
    Down,
    Up,
    North,
    South,
    West,
    East,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis {
    X,
    Y,
    Z,
}

#[allow(dead_code)]
impl Direction {
    pub(crate) const VALUES: [Direction; 6] = [
        Direction::Down,
        Direction::Up,
        Direction::North,
        Direction::South,
        Direction::West,
        Direction::East,
    ];
    /// `Direction.Plane.HORIZONTAL` iteration order.
    pub(crate) const HORIZONTAL: [Direction; 4] = [
        Direction::North,
        Direction::East,
        Direction::South,
        Direction::West,
    ];
    /// `Direction.BY_2D_DATA` order (2D data values 0..3).
    const HORIZONTAL_2D: [Direction; 4] = [
        Direction::South,
        Direction::West,
        Direction::North,
        Direction::East,
    ];

    pub(crate) fn index(self) -> usize {
        match self {
            Direction::Down => 0,
            Direction::Up => 1,
            Direction::North => 2,
            Direction::South => 3,
            Direction::West => 4,
            Direction::East => 5,
        }
    }
    pub(crate) const fn from_index(i: usize) -> Direction {
        match i % 6 {
            0 => Direction::Down,
            1 => Direction::Up,
            2 => Direction::North,
            3 => Direction::South,
            4 => Direction::West,
            _ => Direction::East,
        }
    }
    pub(crate) const fn opposite(self) -> Direction {
        match self {
            Direction::Down => Direction::Up,
            Direction::Up => Direction::Down,
            Direction::North => Direction::South,
            Direction::South => Direction::North,
            Direction::West => Direction::East,
            Direction::East => Direction::West,
        }
    }
    pub(crate) const fn step_x(self) -> i32 {
        match self {
            Direction::West => -1,
            Direction::East => 1,
            _ => 0,
        }
    }
    pub(crate) const fn step_y(self) -> i32 {
        match self {
            Direction::Down => -1,
            Direction::Up => 1,
            _ => 0,
        }
    }
    pub(crate) const fn step_z(self) -> i32 {
        match self {
            Direction::North => -1,
            Direction::South => 1,
            _ => 0,
        }
    }
    pub(crate) const fn axis(self) -> Axis {
        match self {
            Direction::Down | Direction::Up => Axis::Y,
            Direction::North | Direction::South => Axis::Z,
            Direction::West | Direction::East => Axis::X,
        }
    }
    pub(crate) const fn axis_is_horizontal(self) -> bool {
        !matches!(self.axis(), Axis::Y)
    }
    pub(crate) const fn clockwise(self) -> Direction {
        match self {
            Direction::North => Direction::East,
            Direction::East => Direction::South,
            Direction::South => Direction::West,
            Direction::West => Direction::North,
            _ => self,
        }
    }
    pub(crate) const fn counter_clockwise(self) -> Direction {
        match self {
            Direction::North => Direction::West,
            Direction::West => Direction::South,
            Direction::South => Direction::East,
            Direction::East => Direction::North,
            _ => self,
        }
    }
    pub(crate) fn random_horizontal(random: &mut dyn RandomSource) -> Direction {
        Direction::HORIZONTAL[random.next_int_bound(4) as usize]
    }
    pub(crate) fn from_2d_data_value(data: i32) -> Direction {
        let idx = (if data < 0 { -data } else { data } % 4) as usize;
        Direction::HORIZONTAL_2D[idx]
    }
    pub(crate) fn from_3d_data_value(data: i32) -> Direction {
        let idx = (if data < 0 { -data } else { data } % 6) as usize;
        Direction::VALUES[idx]
    }
    pub(crate) fn random(random: &mut dyn RandomSource) -> Direction {
        Direction::VALUES[random.next_int_bound(6) as usize]
    }
    pub(crate) fn from_name(s: &str) -> Direction {
        match s.strip_prefix("minecraft:").unwrap_or(s) {
            "down" => Direction::Down,
            "up" => Direction::Up,
            "north" => Direction::North,
            "south" => Direction::South,
            "west" => Direction::West,
            "east" => Direction::East,
            _ => Direction::North,
        }
    }
    pub(crate) fn from_axis_and_sign(axis: Axis, positive: bool) -> Direction {
        match (axis, positive) {
            (Axis::X, true) => Direction::East,
            (Axis::X, false) => Direction::West,
            (Axis::Y, true) => Direction::Up,
            (Axis::Y, false) => Direction::Down,
            (Axis::Z, true) => Direction::South,
            (Axis::Z, false) => Direction::North,
        }
    }
    pub(crate) fn axis_name(self) -> &'static str {
        match self.axis() {
            Axis::X => "x",
            Axis::Y => "y",
            Axis::Z => "z",
        }
    }
}

impl Axis {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Axis::X => "x",
            Axis::Y => "y",
            Axis::Z => "z",
        }
    }
    pub(crate) fn from_name(s: &str) -> Axis {
        match s.strip_prefix("minecraft:").unwrap_or(s) {
            "x" => Axis::X,
            "y" => Axis::Y,
            _ => Axis::Z,
        }
    }
}
