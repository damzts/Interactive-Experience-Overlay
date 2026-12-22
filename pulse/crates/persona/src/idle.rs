//! When the persona has been quiet long enough to say something unprompted.

#[derive(Debug)]
pub struct Idle {
    gap_ms: u64,
    /// The end of the last line, or of the last attempt. Unset until the first tick.
    quiet_since: Option<u64>,
}

impl Idle {
    pub fn new(gap_ms: u64) -> Self {
        Self { gap_ms, quiet_since: None }
    }

    /// A line is on screen for `est_ms` from now.
    pub fn speaking(&mut self, now: u64, est_ms: u64) {
        self.quiet_since = Some(now.saturating_add(est_ms));
    }

    /// The line was cut, so the quiet starts now.
    pub fn cut(&mut self, now: u64) {
        self.quiet_since = Some(now);
    }

    /// True once per quiet gap. A dropped offer waits a whole gap before the next.
    pub fn due(&mut self, now: u64) -> bool {
        let since = *self.quiet_since.get_or_insert(now);
        let due = self.gap_ms > 0 && now >= since.saturating_add(self.gap_ms);
        if due {
            self.quiet_since = Some(now);
        }
        due
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn speaks_only_after_a_quiet_gap() {
        let mut idle = Idle::new(1_000);
        assert!(!idle.due(0), "not on start-up");
        assert!(idle.due(1_000));
        assert!(!idle.due(1_999));
        idle.speaking(1_999, 500);
        assert!(!idle.due(3_000), "the gap follows the end of the line");
        assert!(idle.due(3_499));
        assert!(!Idle::new(0).due(u64::MAX), "zero turns it off");
    }
}
