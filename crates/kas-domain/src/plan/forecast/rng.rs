//! Seeded splitmix64 generator. Deterministic across builds and platforms.

/// Private PRNG for Monte Carlo draws. No crate dependency.
pub(super) struct Rng {
    state: u64,
}

impl Rng {
    /// Starts a generator from `seed`.
    pub(super) fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    /// Next 64-bit value.
    pub(super) fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^ (mixed >> 31)
    }

    /// Uniform index in `0..len`. Returns 0 when `len` is 0.
    pub(super) fn index(&mut self, len: usize) -> usize {
        let Ok(bound) = u64::try_from(len) else {
            return 0;
        };
        if bound == 0 {
            return 0;
        }
        usize::try_from(self.next_u64() % bound).unwrap_or(0)
    }
}
