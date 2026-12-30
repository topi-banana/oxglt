//! A small Java-compatible `RandomSource` used where vanilla consumes
//! `Level#random`.
//!
//! Minecraft's `LegacyRandomSource` is backed by the classic 48-bit
//! `java.util.Random` linear congruential generator. Reproducing that
//! sequence keeps explosion rays, chain-reaction fuse rolls and primed TNT
//! launch angles deterministic for a given level seed.

const MULTIPLIER: u64 = 0x0005_DEEC_E66D;
const ADDEND: u64 = 0x0000_0000_000B;
const MASK: u64 = (1_u64 << 48) - 1;

/// `net.minecraft.world.level.levelgen.RandomSource` / `LegacyRandomSource`
/// seeded with a single `long`, as used by a vanilla level's `random`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RandomSource {
    seed: u64,
}

impl RandomSource {
    /// `new LegacyRandomSource(long seed)` / `RandomSource.create(seed)`.
    pub fn new(seed: i64) -> Self {
        let mut source = Self { seed: 0 };
        source.set_seed(seed);
        source
    }

    /// `RandomSource#setSeed`.
    pub fn set_seed(&mut self, seed: i64) {
        self.seed = (seed as u64) ^ MULTIPLIER;
    }

    /// `java.util.Random#next(int bits)`.
    fn next_bits(&mut self, bits: u32) -> i32 {
        self.seed = self.seed.wrapping_mul(MULTIPLIER).wrapping_add(ADDEND) & MASK;
        (self.seed >> (48 - bits)) as i32
    }

    /// `RandomSource#nextInt()`.
    pub fn next_int(&mut self) -> i32 {
        self.next_bits(32)
    }

    /// `RandomSource#nextInt(int bound)`, including `java.util.Random`'s
    /// power-of-two fast path and rejection sampling.
    pub fn next_int_bound(&mut self, bound: i32) -> i32 {
        assert!(bound > 0, "bound must be positive");
        if bound.isolate_lowest_one() == bound {
            let bound_i64 = bound as i64;
            let bits = self.next_bits(31) as i64;
            return ((bound_i64 * bits) >> 31) as i32;
        }
        loop {
            let bits = self.next_bits(31);
            let val = bits % bound;
            if bits.wrapping_sub(val).wrapping_add(bound - 1) >= 0 {
                return val;
            }
        }
    }

    /// `RandomSource#nextFloat`.
    pub fn next_float(&mut self) -> f32 {
        self.next_bits(24) as f32 / 16_777_216.0_f32
    }

    /// `RandomSource#nextDouble`.
    pub fn next_double(&mut self) -> f64 {
        let high = (self.next_bits(26) as i64) << 27;
        let low = self.next_bits(27) as i64;
        (high + low) as f64 / 9_007_199_254_740_992.0_f64
    }
}

impl Default for RandomSource {
    fn default() -> Self {
        Self::new(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_java_util_random_seeded_with_zero() {
        // Values from `new java.util.Random(0L)`.
        let mut random = RandomSource::new(0);
        assert_eq!(random.next_int(), -1155484576);
        assert_eq!(random.next_int(), -723955400);
        assert_eq!(random.next_int_bound(20), 9);
        assert_eq!(random.next_int_bound(16), 9);
        assert!((random.next_float() - 0.6374174_f32).abs() < 1.0e-6);
        let mut random = RandomSource::new(42);
        assert_eq!(random.next_double(), 0.7275636800328681);
    }

    #[test]
    fn next_double_stays_in_unit_interval() {
        let mut random = RandomSource::new(0x1234_5678_9abc_def0);
        for _ in 0..100 {
            let value = random.next_double();
            assert!((0.0..1.0).contains(&value));
        }
    }
}
