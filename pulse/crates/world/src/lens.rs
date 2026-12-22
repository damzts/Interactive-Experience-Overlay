//! Traffic made visible: one pulse at the edge of the screen for each message. It is
//! given only that a message happened.

use pulse_wire::stage::{MoteProps, MoteStyle, Place};

pub const SLOTS: u64 = 8;
pub const LIFE_MS: u64 = 1_500;
/// A burst of chat is one flicker of light, not a strobe.
const MIN_GAP_MS: u64 = 200;

#[derive(Default)]
pub struct Lens {
    pulses: u64,
    last: Option<u64>,
}

impl Lens {
    pub fn seen(&mut self, now: u64) -> Option<(u64, MoteProps)> {
        if self.last.is_some_and(|at| now.saturating_sub(at) < MIN_GAP_MS) {
            return None;
        }
        self.last = Some(now);
        let slot = self.pulses % SLOTS;
        self.pulses += 1;
        let place = Place { x: Some(97.0), y: Some(8.0 + slot as f64 * 7.0), w: Some(1.2), h: None };
        Some((slot, MoteProps { style: MoteStyle::Pulse, place }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_burst_is_spaced_out_and_slots_are_reused() {
        let mut lens = Lens::default();
        assert!(lens.seen(0).is_some());
        assert!(lens.seen(199).is_none());
        let slots: std::collections::BTreeSet<u64> =
            (1..40).filter_map(|i| lens.seen(i * 200).map(|(slot, _)| slot)).collect();
        assert_eq!(slots.len() as u64, SLOTS);
    }
}
