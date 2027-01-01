//! Deterministic randomness.
//!
//! TUTOR's `randu x` filled `x` uniformly from `[0,1)`, seeded by the system. For an
//! agent training ground every rollout must be reproducible from a seed, so this is a
//! tiny PCG (permuted congruential generator): 64-bit state, 32-bit output, no
//! dependencies, passes PractRand to the limits anyone has tested it to.

use core::num::Wrapping;

/// A seeded PCG-XSH-RR-64/32 generator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rng {
    state: Wrapping<u64>,
    stream: Wrapping<u64>,
}

const MULT: Wrapping<u64> = Wrapping(6364136223846793005);

impl Rng {
    /// A generator from a seed (two SplitMix64 steps to decorrelate nearby seeds).
    pub fn new(seed: u64) -> Self {
        let mut z = seed.wrapping_add(0x9E3779B97F4A7C15);
        let mut mix = || {
            z = z.wrapping_add(0x9E3779B97F4A7C15);
            let mut x = z;
            x = (x ^ (x >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
            x = (x ^ (x >> 27)).wrapping_mul(0x94D049BB133111EB);
            x ^ (x >> 31)
        };
        let state = mix();
        let stream = mix() | 1;
        Self {
            state: Wrapping(state),
            stream: Wrapping(stream),
        }
    }

    /// The next 32-bit word.
    pub fn next_u32(&mut self) -> u32 {
        self.state = self.state * MULT + self.stream;
        let s = self.state.0;
        let xorshifted = (((s >> 18) ^ s) >> 27) as u32;
        let rot = (s >> 59) as u32;
        xorshifted.rotate_right(rot)
    }

    /// The next 64-bit word.
    pub fn next_u64(&mut self) -> u64 {
        ((self.next_u32() as u64) << 32) | self.next_u32() as u64
    }

    /// Uniform in `[0, 1)` — TUTOR's `randu x`.
    pub fn next_f64(&mut self) -> f64 {
        // 53 random bits is the most an f64 mantissa can hold.
        ((self.next_u64() >> 11) as f64) * (1.0 / (1u64 << 53) as f64)
    }

    /// Uniform in `[0, n)` — TUTOR's `randu x, n`.
    pub fn range(&mut self, n: f64) -> f64 {
        self.next_f64() * n
    }

    /// Uniform in `[lo, hi]`.
    pub fn between(&mut self, lo: f64, hi: f64) -> f64 {
        lo + self.next_f64() * (hi - lo)
    }

    /// A uniform unit vector on the sphere.
    pub fn unit_vector(&mut self) -> [f64; 3] {
        let z = self.between(-1.0, 1.0);
        let phi = self.between(0.0, core::f64::consts::TAU);
        let r = (1.0 - z * z).sqrt();
        [r * phi.cos(), r * phi.sin(), z]
    }

    /// `true` with probability `p`.
    pub fn bernoulli(&mut self, p: f64) -> bool {
        self.next_f64() < p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_sequence() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..100 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
        assert_ne!(Rng::new(1).next_u64(), Rng::new(2).next_u64());
    }

    #[test]
    fn f64_in_unit_interval() {
        let mut r = Rng::new(7);
        let mut mean = 0.0;
        let n = 100_000;
        let mut buckets = [0usize; 10];
        for _ in 0..n {
            let v = r.next_f64();
            assert!((0.0..1.0).contains(&v));
            mean += v;
            buckets[(v * 10.0) as usize] += 1;
        }
        mean /= n as f64;
        assert!((mean - 0.5).abs() < 0.01, "mean {mean}");
        for b in buckets {
            assert!((b as i64 - 10_000).abs() < 500, "bucket {b}");
        }
    }

    #[test]
    fn unit_vectors_are_unit() {
        let mut r = Rng::new(3);
        for _ in 0..1000 {
            let v = r.unit_vector();
            let n = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
            assert!((n - 1.0).abs() < 1e-12);
        }
    }
}
