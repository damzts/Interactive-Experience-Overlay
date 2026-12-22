//! The world's own behaviour: motes drifting by, more of them when chat is lively,
//! and now and then a short glitch. All its randomness lives here, seeded.

use pulse_link::rng::Rng;
use pulse_wire::{
    stage::{MoteProps, MoteStyle, Place},
    vote::Weather,
};
use std::collections::VecDeque;

/// Motes reuse this many ids, so there are never more on screen.
pub const SLOTS: u64 = 12;
/// This many messages inside the window make the world busy.
const BUSY_MESSAGES: usize = 6;
const BUSY_WINDOW_MS: u64 = 30_000;
const GLITCH_MS: u64 = 4_000;
/// How long the weather that chat voted for lasts.
const HELD_MS: u64 = 3 * 60_000;

struct Climate {
    every_ms: (u64, u64),
    life_ms: (u64, u64),
    style: MoteStyle,
}

impl Climate {
    fn of(weather: Weather) -> Self {
        let (every_ms, life_ms, style) = match weather {
            Weather::Calm => ((3_000, 6_000), (7_000, 11_000), MoteStyle::Drift),
            Weather::Busy => ((800, 1_800), (4_000, 7_000), MoteStyle::Drift),
            Weather::Glitch => ((150, 400), (500, 1_200), MoteStyle::Flicker),
        };
        Self { every_ms, life_ms, style }
    }
}

/// One mote to put on screen.
#[derive(Debug, Clone)]
pub struct Spawn {
    pub slot: u64,
    pub props: MoteProps,
    pub ttl_ms: u64,
}

pub struct Ambiance {
    rng: Rng,
    spawned: u64,
    next_at: u64,
    /// Arrival times of recent messages. Only when, never what.
    chat: VecDeque<u64>,
    glitch_from: Option<u64>,
    /// The persona has the floor until then, and the world keeps to its calm pace.
    hushed_until: u64,
    /// The weather chat voted for, and until when.
    held: Option<(Weather, u64)>,
}

impl Ambiance {
    pub fn new(seed: u64) -> Self {
        Self {
            rng: Rng::new(seed),
            spawned: 0,
            next_at: 0,
            chat: VecDeque::new(),
            glitch_from: None,
            hushed_until: 0,
            held: None,
        }
    }

    pub fn chat(&mut self, now: u64) {
        self.chat.push_back(now);
        if self.chat.len() > BUSY_MESSAGES {
            self.chat.pop_front();
        }
    }

    pub fn speaking(&mut self, now: u64, est_ms: u64) {
        self.hushed_until = now.saturating_add(est_ms);
    }

    pub fn quiet(&mut self, now: u64) {
        self.hushed_until = now;
    }

    /// Chat voted for this weather.
    pub fn hold(&mut self, weather: Weather, now: u64) {
        self.held = Some((weather, now + HELD_MS));
    }

    pub fn weather(&mut self, now: u64) -> Weather {
        let from = *self.glitch_from.get_or_insert_with(|| now + self.rng.range(120_000, 300_000));
        if now < self.hushed_until {
            return Weather::Calm;
        }
        if let Some((weather, _)) = self.held.filter(|(_, until)| now < *until) {
            return weather;
        }
        if now >= from + GLITCH_MS {
            self.glitch_from = None;
        } else if now >= from {
            return Weather::Glitch;
        }
        let lively = self.chat.len() >= BUSY_MESSAGES
            && self.chat.front().is_some_and(|at| now.saturating_sub(*at) < BUSY_WINDOW_MS);
        if lively { Weather::Busy } else { Weather::Calm }
    }

    pub fn tick(&mut self, now: u64) -> Option<Spawn> {
        let climate = Climate::of(self.weather(now));
        // A glitch does not wait for the slow schedule of the calm before it.
        self.next_at = self.next_at.min(now + climate.every_ms.1);
        if now < self.next_at {
            return None;
        }
        self.next_at = now + self.rng.range(climate.every_ms.0, climate.every_ms.1);
        let slot = self.spawned % SLOTS;
        self.spawned += 1;
        let size = self.rng.range(4, 18) as f64 / 10.0;
        let place = Place {
            x: Some(self.rng.range(30, 94) as f64),
            y: Some(self.rng.range(5, 65) as f64),
            w: Some(size),
            h: None,
        };
        let ttl_ms = self.rng.range(climate.life_ms.0, climate.life_ms.1);
        Some(Spawn { slot, props: MoteProps { style: climate.style, place }, ttl_ms })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(seed: u64, ms: u64, busy: bool) -> Vec<(u64, Spawn)> {
        let mut world = Ambiance::new(seed);
        let mut out = vec![];
        for now in (0..ms).step_by(100) {
            if busy && now % 1_000 == 0 {
                world.chat(now);
            }
            out.extend(world.tick(now).map(|s| (now, s)));
        }
        out
    }

    #[test]
    fn a_seed_replays_the_same_world() {
        let trace =
            |s| run(s, 60_000, false).iter().map(|(at, m)| (*at, m.ttl_ms, m.props.place.x)).collect::<Vec<_>>();
        assert_eq!(trace(3), trace(3));
        assert_ne!(trace(3), trace(4));
    }

    #[test]
    fn lively_chat_makes_a_livelier_world() {
        let (calm, busy) = (run(1, 100_000, false).len(), run(1, 100_000, true).len());
        assert!(busy > calm * 2, "calm {calm} busy {busy}");
    }

    #[test]
    fn a_glitch_comes_now_and_then_and_passes() {
        let styles: Vec<(u64, MoteStyle)> = run(2, 700_000, false).iter().map(|(at, m)| (*at, m.props.style)).collect();
        let first = styles.iter().find(|(_, s)| *s == MoteStyle::Flicker).expect("a glitch").0;
        assert!(styles.iter().any(|(at, s)| *at > first + GLITCH_MS && *s == MoteStyle::Drift));
    }

    #[test]
    fn the_weather_chat_voted_for_lasts_a_while_but_never_over_the_persona() {
        let mut world = Ambiance::new(1);
        world.hold(Weather::Glitch, 0);
        assert_eq!(world.weather(HELD_MS - 1), Weather::Glitch);
        assert_eq!(world.weather(HELD_MS), Weather::Calm);
        world.hold(Weather::Busy, HELD_MS);
        world.speaking(HELD_MS, 5_000);
        assert_eq!(world.weather(HELD_MS + 1), Weather::Calm);
        assert_eq!(world.weather(HELD_MS + 5_000), Weather::Busy);
    }

    #[test]
    fn the_world_calms_down_while_the_persona_speaks() {
        let mut world = Ambiance::new(1);
        (0..6).for_each(|i| world.chat(i));
        assert_eq!(world.weather(10), Weather::Busy);
        world.speaking(10, 5_000);
        assert_eq!(world.weather(5_009), Weather::Calm);
        assert_eq!(world.weather(5_010), Weather::Busy);
    }
}
