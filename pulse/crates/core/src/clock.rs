/// The time, read once by the shell and passed in, so rules never read a clock.
#[derive(Debug, Clone, Copy)]
pub struct Now {
    /// Wall clock, for timestamps people and faces read.
    pub unix_ms: u64,
    /// Monotonic, for every deadline and rate, so a clock change cannot break them.
    pub mono_ms: u64,
}

impl Now {
    /// Both clocks at `ms`, for tests.
    pub fn at(ms: u64) -> Self {
        Self { unix_ms: ms, mono_ms: ms }
    }
}
