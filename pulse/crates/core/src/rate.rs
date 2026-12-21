//! A token bucket in integer thousandths, so refills never drift.

use serde::{Deserialize, Deserializer, de::Error};

/// Signals per second, written `"20/s"`. A burst may spend one second's worth at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rate(pub u32);

impl<'de> Deserialize<'de> for Rate {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let text = String::deserialize(d)?;
        text.strip_suffix("/s")
            .and_then(|n| n.parse().ok())
            .filter(|n| *n > 0)
            .map(Rate)
            .ok_or_else(|| D::Error::custom(format!("rate {text:?} is not like \"20/s\"")))
    }
}

pub struct Bucket {
    millis: u64,
    at: u64,
}

impl Bucket {
    pub fn full(rate: Rate, now: u64) -> Self {
        Self { millis: u64::from(rate.0) * 1000, at: now }
    }

    pub fn take(&mut self, rate: Rate, now: u64) -> bool {
        let refill = now.saturating_sub(self.at).saturating_mul(u64::from(rate.0));
        self.millis = self.millis.saturating_add(refill).min(u64::from(rate.0) * 1000);
        self.at = self.at.max(now);
        let room = self.millis >= 1000;
        if room {
            self.millis -= 1000;
        }
        room
    }
}
