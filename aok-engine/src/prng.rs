//! The game PRNG (ARCHITECTURE.md §15): xorshift64, integer-only, stored in `GameState`.
//!
//! Used only for match setup, ruin outcomes, conversion rolls, random events and Market offers.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrngState {
    state: u64,
}

/// Replaces a zero seed: xorshift64 never leaves state 0.
const ZERO_SEED: u64 = 0x9E37_79B9_7F4A_7C15;

impl PrngState {
    pub fn from_seed(seed: u64) -> Self {
        Self {
            state: if seed == 0 { ZERO_SEED } else { seed },
        }
    }

    /// Marsaglia's xorshift64 (13, 7, 17); period 2^64 − 1.
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.state = x;
        x
    }

    /// Uniform in `[0, n)`, by modulo; the bias is below 2^-50 for every `n` the game uses.
    /// Panics if `n == 0`.
    pub fn pick_one(&mut self, n: u32) -> u32 {
        assert!(n > 0, "pick_one(0)");
        (self.next_u64() % u64::from(n)) as u32
    }

    /// True with `pct` % chance: one draw, `pick_one(100) < pct`.
    pub fn roll_percent(&mut self, pct: u32) -> bool {
        self.pick_one(100) < pct
    }

    /// An index into `weights`, chosen with probability proportional to its weight; one draw.
    /// Panics if every weight is 0.
    pub fn pick_weighted(&mut self, weights: &[u32]) -> usize {
        let total: u32 = weights.iter().sum();
        let mut r = self.pick_one(total);
        for (i, w) in weights.iter().enumerate() {
            if r < *w {
                return i;
            }
            r -= w;
        }
        unreachable!("r < total")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_reference_sequence() {
        // Reference values of xorshift64 (13, 7, 17) from seed 1.
        let mut p = PrngState::from_seed(1);
        let first: Vec<u64> = (0..3).map(|_| p.next_u64()).collect();
        assert_eq!(
            first,
            [
                1_082_269_761,
                1_152_992_998_833_853_505,
                11_177_516_664_432_764_457
            ]
        );
    }

    #[test]
    fn a_zero_seed_still_moves() {
        let mut p = PrngState::from_seed(0);
        assert_ne!(p.next_u64(), 0);
        assert_eq!(PrngState::from_seed(0), PrngState::from_seed(ZERO_SEED));
    }

    #[test]
    fn same_seed_same_draws() {
        let draws = |seed| {
            let mut p = PrngState::from_seed(seed);
            (0..100).map(|_| p.pick_one(7)).collect::<Vec<_>>()
        };
        assert_eq!(draws(42), draws(42));
        assert_ne!(draws(42), draws(43));
    }

    #[test]
    fn draws_stay_in_range_and_cover_it() {
        let mut p = PrngState::from_seed(7);
        let mut seen = [0u32; 5];
        for _ in 0..1000 {
            seen[p.pick_one(5) as usize] += 1;
        }
        assert!(seen.iter().all(|&n| n > 150), "{seen:?}");
        assert!((0..1000).all(|_| !p.roll_percent(0)));
        assert!((0..1000).all(|_| p.roll_percent(100)));
    }

    #[test]
    fn weighted_picks_follow_the_weights() {
        let mut p = PrngState::from_seed(9);
        let mut counts = [0u32; 3];
        for _ in 0..10_000 {
            counts[p.pick_weighted(&[70, 0, 30])] += 1;
        }
        assert_eq!(counts[1], 0);
        assert!((6_500..7_500).contains(&counts[0]), "{counts:?}");
    }
}
