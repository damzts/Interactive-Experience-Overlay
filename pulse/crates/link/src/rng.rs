//! SplitMix64: small, seeded randomness for nodes, so a logged seed replays a moment.

#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// A number in `from..to`. `from` if the range is empty.
    pub fn range(&mut self, from: u64, to: u64) -> u64 {
        from + self.next_u64() % to.saturating_sub(from).max(1)
    }
}
